//! The page after an apply that the document's door rewrote (the probes p16
//! and p17 of the stage 3 A read), the modes that wait for the page's new
//! path, the command that waits for a typed field, and the Tool summary.
//! Gate map: covers ui::op_draft (land_page_edit, op_draft_merge::landed,
//! op_draft_runs).
//! Provenance: our own tests; no vendor material.

use camcraft_app::commands::{CreateOperation, GenerateOperation};
use camcraft_app::machining2d::PassStart;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{CoolantMode, OpParams, OpStatus, OpType, SrcRef, Tilt, seed_params, status_of};
use camcraft_app::{model, project};

use super::{TOOL, depth, live, open, run, temp, two_pockets, type_depth};
use crate::state::UiTarget;
use crate::op_draft::Mode;
use crate::state::{CommandKind, State};

/// The pockets of `two_pockets` and a 2D Offset "Off" beside them, its page open.
fn offset(tilt: Option<Tilt>) -> State {
    let mut state = two_pockets();
    let mut params = seed_params(OpType::Offset2D.ordinal());
    if let Some(slot) = params.tilt_slot() {
        *slot = tilt;
    }
    let world = &state.world;
    state.history.execute(world, CreateOperation::new(world, "Off", TOOL, SrcRef::Stock, params).expect("offset"));
    state.doc_version += 1;
    open(&mut state, "Off");
    state
}

fn entry_start(params: &OpParams) -> (Entry3D, PassStart) {
    match params {
        OpParams::Offset2D { entry, pass_start, .. } => (*entry, *pass_start),
        other => panic!("a 2D Offset, not {other:?}"),
    }
}

fn saved(state: &mut State, file: &str, name: &str) -> OpParams {
    let path = temp(file);
    run(state, CommandKind::SaveProjectFile(path.clone()));
    let world = camcraft_app::world::new_world();
    project::load(&world, &path).unwrap_or_else(|e| panic!("load: {e}"));
    let _ = std::fs::remove_file(&path);
    model::find_by_name(&world, name).and_then(|e| model::operation_of(&world, &e)).map(|op| op.params).unwrap_or_else(|| panic!("no {name}"))
}

fn apply(state: &mut State, name: &str) {
    state.apply_operation_params(name);
    state.drain_actions();
    state.sync_ops_ui();
}

/// p16 (#3843): "Pass starts at" off Auto with the seed Helix; the door makes
/// it Arc. The page shows Arc, has no edit left, and the file has Arc.
#[test]
fn the_page_takes_the_entry_that_the_door_wrote() {
    let mut state = offset(None);
    assert_eq!(entry_start(&state.op_ui.params), (Entry3D::Helix, PassStart::Auto), "the seed");
    if let OpParams::Offset2D { pass_start, .. } = &mut state.op_ui.params {
        *pass_start = PassStart::Inside;
    }
    let steps = state.history.done_len();
    apply(&mut state, "Off");
    assert_eq!(entry_start(&live(&state, "Off").params), (Entry3D::Arc, PassStart::Inside), "the door");
    assert_eq!(entry_start(&state.op_ui.params), (Entry3D::Arc, PassStart::Inside), "the page shows what the door wrote");
    assert!(!state.has_page_edits(), "no edit is left to apply");
    assert_eq!(entry_start(&saved(&mut state, "p16.camproj", "Off")), (Entry3D::Arc, PassStart::Inside), "file == page == document");
    assert_eq!(state.history.done_len(), steps + 1, "one undo step, no second apply");
}

/// p17 (#2599): new angles on a legacy tilt take the current frame basis.
#[test]
fn the_page_takes_the_tilt_basis_that_the_door_wrote() {
    let legacy = Tilt { basis_version: 0, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] };
    let mut state = offset(Some(legacy));
    assert_eq!(live(&state, "Off").params.tilt().map(|t| t.basis_version), Some(0), "an old file's tilt");
    if let Some(Some(t)) = state.op_ui.params.tilt_slot() {
        t.b_deg = 180.0;
    }
    apply(&mut state, "Off");
    let doc = live(&state, "Off").params.tilt();
    assert!(doc.is_some_and(|t| t.basis_version > 0 && t.b_deg == 180.0), "the door: {doc:?}");
    assert_eq!(state.op_ui.params.tilt(), doc, "the page shows the document's tilt");
    assert!(!state.has_page_edits());
    assert_eq!(saved(&mut state, "p17.camproj", "Off").tilt(), doc, "the file keeps the new basis");
}

/// An edit after the apply was sent stays an edit; the rest is the document's.
#[test]
fn a_later_edit_stays_on_the_page_after_the_apply() {
    let mut state = offset(None);
    if let OpParams::Offset2D { pass_start, .. } = &mut state.op_ui.params {
        *pass_start = PassStart::Inside;
    }
    state.apply_operation_params("Off");
    state.op_ui.coolant = CoolantMode::Mist;
    state.drain_actions();
    state.sync_ops_ui();
    assert_eq!(entry_start(&state.op_ui.params), (Entry3D::Arc, PassStart::Inside));
    assert_eq!(state.op_ui.coolant, CoolantMode::Mist, "typed after the apply was queued");
    assert_eq!(state.page_edits().len(), 1, "one edit left: {:?}", state.page_edits());
}

fn generated(state: &mut State) {
    for name in ["Rough", "Finish"] {
        let world = &state.world;
        state.history.execute(world, GenerateOperation::new(world, name).expect("a pocket path"));
    }
    state.doc_version += 1;
    state.sync_ops_ui();
}

fn current(state: &State, name: &str) -> bool {
    model::find_by_name(&state.world, name).is_some_and(|e| status_of(&state.world, &e) == OpStatus::Ok)
}

/// Simulate with an edit on the page: the edit is applied, the operation
/// generates, and the transport starts on the new path, never on the old.
#[test]
fn simulate_waits_for_the_new_path_of_the_page() {
    let mut state = two_pockets();
    generated(&mut state);
    type_depth(&mut state, -25.0);
    assert!(!state.page_before_mode(Mode::Simulate), "it waits");
    assert!(state.sim.is_none() && state.status.contains("starts when"), "{}", *state.status);
    state.settle();
    assert_eq!(depth(&state, "Rough"), -25.0);
    assert!(current(&state, "Rough"), "the new path is in");
    assert!(state.sim.is_some(), "and the transport plays it: {}", *state.status);
    // Without edits it starts at once.
    state.sim = None;
    assert!(state.page_before_mode(Mode::Simulate));
}

/// Deviate the same: no verdict is taken from the old path.
#[test]
fn deviate_waits_for_the_new_path_of_the_page() {
    let mut state = two_pockets();
    generated(&mut state);
    type_depth(&mut state, -25.0);
    assert!(!state.page_before_mode(Mode::Deviate));
    assert!(state.program_sim.is_none(), "no verdict of the old numbers");
    state.settle();
    assert_eq!(depth(&state, "Rough"), -25.0);
    assert!(state.op_page.then.is_none(), "the wait ended: {}", *state.status);
}

/// Two drains without a draw (the post timer): the command still waits for
/// the typed field (read of stage 3 A, finding 4).
#[test]
fn two_drains_without_a_draw_still_wait_for_the_typed_field() {
    let mut state = two_pockets();
    state.op_page.typing = true;
    let path = temp("two-drains.camproj");
    state.pending.push_back(CommandKind::SaveProjectFile(path.clone()));
    state.drain_actions();
    state.drain_actions();
    assert!(!path.exists(), "nothing is written while a number is in the field");
    state.op_page.typing = false;
    state.drain_actions();
    assert!(path.exists(), "{}", *state.status);
    let _ = std::fs::remove_file(path);
}

/// The read's probe n1: Apply first, then Simulate with no edit left. The
/// path is stale, so the transport waits for the new one.
#[test]
fn simulate_after_an_apply_waits_for_the_new_path() {
    let mut state = two_pockets();
    generated(&mut state);
    type_depth(&mut state, -25.0);
    apply(&mut state, "Rough");
    assert!(!state.has_page_edits() && !current(&state, "Rough"), "applied, stale");
    assert!(!state.page_before_mode(Mode::Simulate), "no old path plays");
    assert!(state.sim.is_none() && state.status.contains("out of date"), "{}", *state.status);
    state.settle();
    assert!(current(&state, "Rough") && state.sim.is_some(), "{}", *state.status);
}

/// Each command that reads the document or leaves it waits for the page's
/// edits, and one that may run beside an open draft does not (the table of
/// `needs_the_page`, one row each; 4h).
#[test]
fn the_commands_that_read_the_document_wait_for_the_page_and_the_others_do_not() {
    use crate::op_draft::needs_the_page;
    use std::path::PathBuf;
    let path = || PathBuf::from("x");
    let waits: Vec<(CommandKind, &str)> = vec![
        (CommandKind::SaveProjectDialog, "not saved"),
        (CommandKind::SaveProjectAsDialog, "not saved"),
        (CommandKind::SaveProjectFile(path()), "not saved"),
        (CommandKind::ResolveUnsaved(crate::unsaved::UnsavedChoice::Save), "not saved"),
        (CommandKind::PostProgramDialog, "not posted"),
        (CommandKind::PostProgramFile(path()), "not posted"),
        (CommandKind::PostProgramFolder(path()), "not posted"),
        (CommandKind::ExportAgieInspection("A".into()), "not exported"),
        (CommandKind::SetupSheetDialog, "not exported"),
        (CommandKind::SetupSheetFile(path()), "not exported"),
        (CommandKind::ToolListExportDialog(None), "not exported"),
        (CommandKind::ToolListExportFile { setup: None, path: path() }, "not exported"),
        (CommandKind::SheetReportExport { setup: None, path: None }, "not exported"),
        (CommandKind::ExportStockDialog, "not exported"),
        (CommandKind::ExportStockFile(path()), "not exported"),
        (CommandKind::GenerateOperation("Rough".into()), "not generated"),
        (CommandKind::GenerateOperationDraft("Rough".into()), "not generated"),
        (CommandKind::RegenerateAll, "not regenerated"),
        (CommandKind::RegenerateSetup(None), "not regenerated"),
        (CommandKind::RegenerateProgram, "not regenerated"),
        (CommandKind::NewDocument, "the document stays open"),
        (CommandKind::OpenProjectDialog, "the document stays open"),
        (CommandKind::OpenProjectFile(path()), "the document stays open"),
        (CommandKind::OpenProjectReadOnly(path()), "the document stays open"),
        (CommandKind::OpenRecent(camcraft_app::recent::RecentKind::Project, path()), "the document stays open"),
        (CommandKind::Quit, "the document stays open"),
        (CommandKind::AddSetup { carry: false }, "setup not added"),
        (CommandKind::AddSetup { carry: true }, "setup not added"),
        (CommandKind::ChangeOperationKind { name: "Rough".into(), kind: 0 }, "the kind is not changed"),
        (CommandKind::SetOperationGeometry { name: "Rough".into(), items: Vec::new() }, "the pick is not made"),
        (CommandKind::ReplaceOperationGeometry { name: "Rough".into(), items: Vec::new() }, "the pick is not made"),
    ];
    for (command, words) in &waits {
        assert_eq!(needs_the_page(command, "Rough"), Some(*words), "{command:?}");
    }
    let state = State::new();
    let id = state.document_id();
    for command in [CommandKind::ActivateDocument(id), CommandKind::CloseDocument(id)] {
        assert_eq!(needs_the_page(&command, "Rough"), Some("the document stays open"), "{command:?}");
    }
    // Another operation's generate, another operation's kind and the others
    // run beside the draft.
    for command in [
        CommandKind::GenerateOperation("Finish".into()),
        CommandKind::ChangeOperationKind { name: "Finish".into(), kind: 0 },
        CommandKind::Undo,
        CommandKind::Redo,
        CommandKind::FrameAll,
        CommandKind::Select(None),
    ] {
        assert_eq!(needs_the_page(&command, "Rough"), None, "{command:?}");
    }
}

/// A draft belongs to the operation that it was read from. A
/// delete that no history step of the page saw (an agent, a script) and a new
/// operation under the name leave the old edits behind.
#[test]
fn the_edits_of_a_deleted_operation_do_not_land_on_a_new_one_of_its_name() {
    let mut state = two_pockets();
    type_depth(&mut state, -25.0);
    let gone = camcraft_app::commands::DeleteOperation::new(&state.world, "Rough").expect("delete");
    state.history.execute(&state.world, gone);
    state.doc_version += 1;
    crate::actions::target(&mut state, UiTarget::Stock);
    state.sync_ops_ui();
    let mut params = live(&state, "Finish").params;
    if let OpParams::Pocket { bottom_z, .. } = &mut params {
        bottom_z.offset = -7.0;
    }
    let make = CreateOperation::new(&state.world, "Rough", TOOL, SrcRef::Stock, params).expect("a new Rough");
    state.history.execute(&state.world, make);
    state.doc_version += 1;
    state.sync_ops_ui();
    run(&mut state, CommandKind::SaveProjectFile(temp("identity.camproj")));
    assert_eq!(depth(&state, "Rough"), -7.0, "the new Rough keeps its own depth: {}", *state.status);
    let _ = std::fs::remove_file(temp("identity.camproj"));
}

/// The holes are found beside the numbers that the page shows.
/// Edits that the document refuses stop the detection; they are not stored as
/// if they were applied.
#[test]
fn detect_holes_with_refused_edits_on_the_page_stops_and_keeps_the_edits() {
    let mut state = two_pockets();
    let (top, bottom) = match &live(&state, "Rough").params {
        OpParams::Pocket { top_z, bottom_z, .. } => (*top_z, *bottom_z),
        other => panic!("a pocket, not {other:?}"),
    };
    // The bottom above the top: the document refuses this.
    type_depth(&mut state, top.offset + 5.0);
    let before = live(&state, "Rough");
    state.detect_holes("Rough");
    state.drain_actions();
    assert_eq!(live(&state, "Rough"), before, "nothing was stored");
    assert!(state.has_page_edits(), "the refused edits are still on the page");
    assert!(state.status.contains("holes not detected"), "{}", *state.status);
    let _ = bottom;
}

/// A pick on the page's operation is a later word than a Source
/// that is still a draft, so the draft goes in first, and a refusal stops the pick.
#[test]
fn a_pick_waits_for_the_edits_of_the_page() {
    let mut state = two_pockets();
    type_depth(&mut state, -25.0);
    run(&mut state, CommandKind::SetOperationGeometry { name: "Rough".into(), items: Vec::new() });
    assert_eq!(depth(&state, "Rough"), -25.0, "the edit went in before the pick: {}", *state.status);
}

/// An operation whose page was left with an edit has an old
/// path. Simulate from another page generates it first, and the transport
/// plays the new cut.
#[test]
fn simulate_after_leaving_an_edited_page_plays_the_new_cut() {
    let mut state = two_pockets();
    generated(&mut state);
    type_depth(&mut state, -25.0);
    open(&mut state, "Finish");
    state.drain_actions();
    state.sync_ops_ui();
    assert_eq!(depth(&state, "Rough"), -25.0, "leaving applied the edit");
    assert!(!current(&state, "Rough"), "and its path is old");
    assert!(!state.page_before_mode(Mode::Simulate), "it waits for the new path");
    assert!(state.sim.is_none(), "{}", *state.status);
    state.settle();
    assert!(current(&state, "Rough"), "the new path is in");
    assert!(state.sim.is_some(), "and the transport plays it: {}", *state.status);
}

/// Three operations, the middle one failing to generate, the last one out of
/// date: the last is made new, the middle is left out and named, its old path
/// never plays, and the rest plays with the check marked "partly checked".
#[test]
fn a_failing_operation_is_left_out_and_the_rest_plays_new_paths() {
    let mut state = two_pockets();
    let mut params = live(&state, "Finish").params;
    if let OpParams::Pocket { bottom_z, .. } = &mut params {
        bottom_z.offset = -5.0;
    }
    let make = CreateOperation::new(&state.world, "Last", TOOL, SrcRef::Stock, params).expect("a third pocket");
    state.history.execute(&state.world, make);
    state.doc_version += 1;
    for name in ["Rough", "Finish", "Last"] {
        let world = &state.world;
        state.history.execute(world, GenerateOperation::new(world, name).expect("a path"));
    }
    // Finish can no longer be made: its bottom lies above its top (written past the door).
    let entity = model::find_by_name(&state.world, "Finish").expect("Finish");
    let mut broken = live(&state, "Finish");
    if let OpParams::Pocket { bottom_z, .. } = &mut broken.params {
        bottom_z.offset = 30.0;
    }
    broken.stamp = None;
    entity.entity_view(&state.world).set(broken);
    // Last is edited by its door: its path is old.
    let mut deeper = live(&state, "Last").params;
    if let OpParams::Pocket { bottom_z, .. } = &mut deeper {
        bottom_z.offset = -9.0;
    }
    run(&mut state, CommandKind::EditOperationParams { name: "Last".into(), params: deeper });
    state.doc_version += 1;
    state.sync_ops_ui();
    assert!(!state.page_before_mode(Mode::Simulate), "it waits for the new paths");
    for _ in 0..4 {
        state.drain_actions();
    }
    assert!(current(&state, "Last"), "the old path of the last operation was made new");
    let played = crate::egui_app::shell::sim_script(&state);
    assert!(!played.ops.iter().any(|n| n == "Finish"), "an old path never plays: {:?}", played.ops);
    assert!(played.ops.iter().any(|n| n == "Last") && played.ops.iter().any(|n| n == "Rough"), "{:?}", played.ops);
    assert!(state.sim.is_some(), "the rest plays: {}", *state.status);
    assert!(state.status.contains("partly checked") && state.status.contains("Finish is left out"), "{}", *state.status);
}

/// A quick-add from a page whose edits the document refuses
/// makes no operation.
#[test]
fn a_refused_page_adds_no_other_operation() {
    let mut state = two_pockets();
    let count = |s: &State| camcraft_app::setup::operation_order(&s.world).len();
    let before = count(&state);
    type_depth(&mut state, 30.0); // the bottom above the top
    crate::actions::add_operation(&mut state, OpType::Face.ordinal());
    state.drain_actions();
    assert_eq!(count(&state), before, "no new operation: {}", *state.status);
    assert!(state.status.contains("operation not added"), "{}", *state.status);
}
