//! The edit rule of the operation page, without a window: what survives a
//! change of the document, and that no way out loses an edit or runs with an
//! older number than the page shows.
//! Gate map: covers ui::op_draft.
//! Provenance: our own tests; no vendor material.

use std::path::PathBuf;

use camcraft_app::commands::{AddTool, CreateOperation, SetStock};
use camcraft_app::operation::{CoolantMode, Height, HeightReference, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{model, project};

use super::NextEsc;
use crate::state::{CommandKind, State, UiTarget};

const TOOL: &str = "EM-0600-4FL";
const OTHER: &str = "EM-0400-2FL";

/// Two pockets in a block, and the page of the first one open.
pub(crate) fn two_pockets() -> State {
    let mut state = State::new();
    let world = &state.world;
    for name in [OTHER, TOOL] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
        state.history.execute(world, AddTool::new(world, name, tool).expect("tool"));
    }
    state.history.execute(world, SetStock::new(world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 40.0 }, Location::default()).expect("stock"));
    for name in ["Rough", "Finish"] {
        let mut params = seed_params(OpType::Pocket.ordinal());
        if let OpParams::Pocket { top_z, bottom_z, .. } = &mut params {
            *top_z = Height::of(HeightReference::TopOfStock, 0.0);
            *bottom_z = Height::of(HeightReference::TopOfStock, -5.0);
        }
        state.history.execute(world, CreateOperation::new(world, name, TOOL, SrcRef::Stock, params).expect("pocket"));
    }
    state.doc_version += 1;
    open(&mut state, "Rough");
    state
}

pub(crate) fn open(state: &mut State, name: &str) {
    crate::actions::target(state, UiTarget::Operation(name.into()));
    state.pending.push_back(CommandKind::Select(Some(name.into())));
    state.drain_actions();
    state.sync_ops_ui();
}

fn live(state: &State, name: &str) -> Operation {
    model::find_by_name(&state.world, name).and_then(|e| model::operation_of(&state.world, &e)).unwrap_or_else(|| panic!("no {name}"))
}

pub(crate) fn depth(state: &State, name: &str) -> f64 {
    depth_of(&live(state, name).params)
}

fn depth_of(params: &OpParams) -> f64 {
    match params {
        OpParams::Pocket { bottom_z, .. } => bottom_z.offset,
        other => panic!("a pocket, not {other:?}"),
    }
}

pub(crate) fn type_depth(state: &mut State, z: f64) {
    let OpParams::Pocket { bottom_z, .. } = &mut state.op_ui.params else { panic!("a pocket page") };
    bottom_z.offset = z;
}

fn type_stepdown(state: &mut State, v: f64) {
    let OpParams::Pocket { stepdown, .. } = &mut state.op_ui.params else { panic!("a pocket page") };
    *stepdown = v;
}

fn stepdown_of(params: &OpParams) -> f64 {
    match params {
        OpParams::Pocket { stepdown, .. } => *stepdown,
        other => panic!("a pocket, not {other:?}"),
    }
}

fn run(state: &mut State, command: CommandKind) {
    state.pending.push_back(command);
    state.drain_actions();
    state.sync_ops_ui();
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("camcraft-op-draft-{}-{name}", std::process::id()))
}

/// The rule of 10.1: the document changes, the edits stay, the other fields
/// take the new values.
#[test]
fn edits_stay_when_the_document_changes_beside_them() {
    let mut state = two_pockets();
    type_depth(&mut state, -25.0);
    // Another operation changes, and an undo of it.
    run(&mut state, CommandKind::EditOperationCoolant { name: "Finish".into(), coolant: CoolantMode::Mist });
    assert_eq!(depth_of(&state.op_ui.params), -25.0);
    run(&mut state, CommandKind::Undo);
    assert_eq!(depth_of(&state.op_ui.params), -25.0);
    assert!(state.has_page_edits() && depth(&state, "Rough") == -5.0, "still an edit, and not in the document");
    // The same operation changes in another field: an agent, or a tool number.
    let mut params = live(&state, "Rough").params;
    if let OpParams::Pocket { stepdown, .. } = &mut params {
        *stepdown = 1.25;
    }
    run(&mut state, CommandKind::EditOperationParams { name: "Rough".into(), params });
    assert_eq!((depth_of(&state.op_ui.params), stepdown_of(&state.op_ui.params)), (-25.0, 1.25), "mine and theirs");
    // Theirs is in the document and mine is one edit over it.
    assert_eq!(state.page_edits().len(), 1);
    run(&mut state, CommandKind::GenerateOperation("Finish".into()));
    assert_eq!(depth_of(&state.op_ui.params), -25.0, "a toolpath of another operation landed");
}

/// The tool is an edit like each other one, with the feeds that it brings.
#[test]
fn the_tool_the_source_and_the_coolant_are_edits_of_the_page() {
    let mut state = two_pockets();
    type_stepdown(&mut state, 1.5);
    state.put_tool_in_draft(OTHER);
    state.op_ui.coolant = CoolantMode::Mist;
    assert_eq!(live(&state, "Rough").tool, TOOL, "nothing is applied yet");
    let steps = state.history.done_len();
    let shown = state.op_ui.params.clone();
    state.apply_operation_params("Rough");
    state.drain_actions();
    let op = live(&state, "Rough");
    assert_eq!((op.tool.as_str(), op.coolant, stepdown_of(&op.params)), (OTHER, CoolantMode::Mist, 1.5));
    assert_eq!(op.params, shown, "the document has the numbers that the page showed");
    assert_eq!(state.history.done_len(), steps + 1, "one undo step");
    assert!(state.status.starts_with("Rough: ") && state.status.ends_with(" applied"), "{}", *state.status);
}

/// Each way out of the page or into an output: the document has the number of
/// the page before anything reads it. The page showed -25 and the file
/// got -5 before.
#[test]
fn every_way_out_applies_the_edit_first() {
    type Way = fn(&mut State);
    let ways: &[(&str, Way)] = &[
        ("a click on another row", |s| open(s, "Finish")),
        ("a field button in Issues", |s| crate::egui_app::issues_card::refusal_field::open(s, &egui::Context::default(), "Finish", "Bottom Z")),
        ("the stock of the setup", |s| crate::actions::target(s, UiTarget::Stock)),
        ("the tool page", |s| crate::actions::target(s, UiTarget::Tool(TOOL.into()))),
        ("Close", |s| s.close_operation_editor("Rough")),
        ("Generate on the page", |s| s.generate_operation("Rough")),
        ("Generate of the ribbon and Ctrl+G", crate::actions::generate_selected),
        ("Regenerate stale", crate::regenerate_actions::regenerate_stale),
        ("Regenerate all", crate::regenerate_actions::regenerate_all),
        ("Regenerate stale of one setup", |s| crate::regenerate_actions::regenerate_stale_of_setup(s, None)),
        ("the status bar's regenerate", |s| s.pending.push_back(CommandKind::RegenerateAll)),
        ("Save", |s| s.pending.push_back(CommandKind::SaveProjectFile(temp("way.camproj")))),
        ("Post", |s| s.pending.push_back(CommandKind::PostProgramFile(temp("way.nc")))),
        ("Post, one file per operation", |s| s.pending.push_back(CommandKind::PostProgramFolder(temp("way")))),
        ("the Post window opens", crate::actions::post_program),
        ("Post in the Post window", |s| {
            s.pending.push_back(CommandKind::ApplyPostDialog { edit: Default::default(), post_path: Some(temp("way.nc")), per_op_dir: None, program_prefix: None });
        }),
        ("New", |s| s.pending.push_back(CommandKind::NewDocument)),
        ("Quit", |s| s.pending.push_back(CommandKind::Quit)),
        ("Copy", |s| s.copy_operation("Rough")),
        ("a new operation", |s| crate::actions::add_operation(s, OpType::Face.ordinal())),
    ];
    for (what, way) in ways {
        let mut state = two_pockets();
        let first = state.document_id();
        type_depth(&mut state, -25.0);
        way(&mut state);
        // Two frames: a new page takes over in the first.
        for _ in 0..2 {
            state.drain_actions();
            state.sync_ops_ui();
        }
        if state.document_id() != first {
            assert!(state.activate_document(first), "{what}: back to the first document");
        }
        assert_eq!(depth(&state, "Rough"), -25.0, "{what}: {}", *state.status);
        if state.op_page.note.is_none() && !matches!(*what, "New") {
            assert!(!state.has_page_edits(), "{what}: nothing is left over");
        }
    }
    for name in ["way.camproj", "way.nc"] {
        let _ = std::fs::remove_file(temp(name));
    }
    let _ = std::fs::remove_dir_all(temp("way"));
}

/// The saved file has the number of the page.
#[test]
fn a_save_writes_the_number_that_the_page_shows() {
    let mut state = two_pockets();
    type_depth(&mut state, -25.0);
    let path = temp("save.camproj");
    run(&mut state, CommandKind::SaveProjectFile(path.clone()));
    let world = camcraft_app::world::new_world();
    project::load(&world, &path).unwrap_or_else(|e| panic!("load: {e}"));
    let saved = model::find_by_name(&world, "Rough").and_then(|e| model::operation_of(&world, &e)).expect("Rough");
    assert_eq!(depth_of(&saved.params), -25.0);
    assert!(state.status.contains("Rough: 1 edit applied"), "{}", *state.status);
    assert!(!state.history.is_dirty(), "the save has the edit, so nothing is unsaved");
    let _ = std::fs::remove_file(path);
}

/// An edit that the document refuses keeps the user on the page: the run does
/// not start, and the way out is taken back.
#[test]
fn a_refused_edit_keeps_the_page_and_stops_the_run() {
    type Way = fn(&mut State);
    let ways: &[(&str, Way)] = &[
        ("a click on another row", |s| {
            crate::actions::target(s, UiTarget::Operation("Finish".into()));
            s.pending.push_back(CommandKind::Select(Some("Finish".into())));
        }),
        ("a field button in Issues", |s| crate::egui_app::issues_card::refusal_field::open(s, &egui::Context::default(), "Finish", "Bottom Z")),
        ("Close", |s| s.close_operation_editor("Rough")),
        ("Save", |s| s.pending.push_back(CommandKind::SaveProjectFile(temp("refused.camproj")))),
        ("Post", |s| s.pending.push_back(CommandKind::PostProgramFile(temp("refused.nc")))),
        ("Generate", |s| s.generate_operation("Rough")),
        ("Quit", |s| s.pending.push_back(CommandKind::Quit)),
        ("New", |s| s.pending.push_back(CommandKind::NewDocument)),
    ];
    for (what, way) in ways {
        let mut state = two_pockets();
        type_stepdown(&mut state, 2.5);
        type_depth(&mut state, 3.0); // over the top: no cut
        let (first, steps) = (state.document_id(), state.history.done_len());
        way(&mut state);
        state.drain_actions();
        state.sync_ops_ui();
        assert_eq!(state.pane_target(), UiTarget::Operation("Rough".into()), "{what}");
        assert_eq!((depth_of(&state.op_ui.params), stepdown_of(&state.op_ui.params)), (3.0, 2.5), "{what}: the edits stay");
        assert_eq!(state.history.done_len(), steps, "{what}: nothing is half applied");
        assert!(state.status.contains("the edits of Rough are not applied"), "{what}: {}", *state.status);
        assert!(!state.request_quit && state.document_id() == first, "{what}");
        if matches!(*what, "a click on another row" | "a field button in Issues" | "Close") {
            assert_eq!(state.selected_names(), vec!["Rough".to_owned()], "{what}: what the click that left queued does not run");
        }
        let mark = state.op_page.mark.as_ref().map(|(page, mark)| (page.as_str(), mark.label));
        assert_eq!(mark, Some(("Rough", Some("Bottom Z"))), "{what}: the wrong field is marked, not the right one");
        assert!(!temp("refused.camproj").exists() && !temp("refused.nc").exists(), "{what}: no file");
    }
}

/// Esc: the edits, then the page. The line says what the next one does, and
/// Undo takes a discard back.
#[test]
fn esc_drops_the_edits_then_closes_and_undo_brings_them_back() {
    let mut state = two_pockets();
    assert_eq!(state.esc_line(), "Esc closes this page");
    assert_eq!(state.esc_footer(), None, "nothing pending: the footer says nothing");
    type_depth(&mut state, -25.0);
    assert_eq!(state.esc_line(), "1 edit not applied \u{b7} Esc discards it");
    assert_eq!(state.esc_footer().as_deref(), Some("1 edit not applied \u{b7} Esc discards it"), "an edit: the footer says it");
    type_stepdown(&mut state, 1.5);
    assert_eq!(state.esc_line(), "2 edits not applied \u{b7} Esc discards them");
    state.op_page.typing = true;
    assert_eq!(state.esc_line(), "2 edits not applied \u{b7} Esc takes back this field");
    state.op_page.typing = false;
    let steps = state.history.done_len();
    state.page_esc(NextEsc::Edits);
    state.drain_actions();
    assert_eq!(depth_of(&state.op_ui.params), -5.0);
    assert_eq!(state.pane_target(), UiTarget::Operation("Rough".into()), "it stays on the page");
    assert_eq!((state.esc_line().as_str(), state.history.done_len()), ("Esc closes this page", steps));
    run(&mut state, CommandKind::Undo);
    assert_eq!((depth_of(&state.op_ui.params), stepdown_of(&state.op_ui.params)), (-25.0, 1.5), "{}", *state.status);
    assert_eq!(state.history.done_len(), steps, "the document is not touched");
    // Discarded again, closed, and brought back from another page.
    state.page_esc(NextEsc::Edits);
    state.page_esc(NextEsc::Close);
    state.drain_actions();
    assert_eq!(state.pane_target(), UiTarget::None);
    run(&mut state, CommandKind::Undo);
    assert_eq!(state.pane_target(), UiTarget::Operation("Rough".into()));
    assert_eq!(depth_of(&state.op_ui.params), -25.0);
}

/// A discard that something came after is gone: Undo is the document's again.
#[test]
fn undo_takes_a_discard_back_only_when_it_was_the_last_thing() {
    let mut state = two_pockets();
    type_depth(&mut state, -25.0);
    state.page_esc(NextEsc::Edits);
    run(&mut state, CommandKind::EditOperationCoolant { name: "Finish".into(), coolant: CoolantMode::Mist });
    run(&mut state, CommandKind::Undo);
    assert_eq!(depth_of(&state.op_ui.params), -5.0);
    assert_eq!(live(&state, "Finish").coolant, CoolantMode::default(), "the document's step was undone");
}

/// One Undo takes back what a way out applied.
#[test]
fn undo_takes_back_what_leaving_applied() {
    let mut state = two_pockets();
    type_depth(&mut state, -25.0);
    type_stepdown(&mut state, 1.5);
    open(&mut state, "Finish");
    assert_eq!(depth(&state, "Rough"), -25.0);
    assert!(state.status.contains("Rough: 2 edits applied"), "{}", *state.status);
    run(&mut state, CommandKind::Undo);
    let op = live(&state, "Rough");
    assert_eq!(depth_of(&op.params), -5.0);
    assert_ne!(stepdown_of(&op.params), 1.5);
}

/// A number that is still in its field is not in the draft. A command that
/// reads the page waits until the field has ended.
#[test]
fn a_command_waits_for_the_field_that_is_typed_in() {
    let mut state = two_pockets();
    state.op_page.typing = true;
    let path = temp("typing.camproj");
    state.pending.push_back(CommandKind::SaveProjectFile(path.clone()));
    state.drain_actions();
    assert!(state.op_page.end_typing && !path.exists(), "the field ends first");
    // The next frame: the field gave its number to the draft.
    type_depth(&mut state, -25.0);
    state.op_page.typing = false;
    state.op_page.end_typing = false;
    state.drain_actions();
    assert!(path.exists() && depth(&state, "Rough") == -25.0, "{}", *state.status);
    let _ = std::fs::remove_file(path);
}

#[path = "op_draft_door_tests.rs"]
mod doors;
#[path = "op_draft_reads_tests.rs"]
mod reads;
#[path = "op_draft_new_source.rs"]
pub(super) mod new_source;
#[path = "op_draft_new_source_doors.rs"]
mod new_source_doors;
#[path = "op_draft_new_version.rs"] mod new_version; #[path = "op_draft_open_tests.rs"] mod feeds_on_the_page;
#[path = "op_draft_other_source.rs"] mod other_source;
#[path = "op_draft_subject.rs"] mod subject;
#[path = "op_draft_gone_source.rs"] mod gone_source;
#[path = "op_draft_where_it_stands.rs"] mod where_it_stands;
#[path = "op_draft_stock_side.rs"] mod stock_side;
#[path = "op_draft_two_bodies.rs"]
mod two_bodies;
#[path = "op_draft_turn_doors.rs"]
pub(crate) mod turn_doors;
#[path = "op_draft_turn_chains.rs"]
mod turn_chains;
#[path = "op_draft_turn_source.rs"]
mod turn_source;
#[path = "op_draft_turn_order.rs"]
mod turn_order;

#[test]
fn review_s12_undo_delete_restores_pending_values() {
    let mut state = two_pockets();
    let generate = camcraft_app::commands::GenerateOperation::new(&state.world, "Rough").expect("pocket path");
    state.history.execute(&state.world, generate);
    state.doc_version += 1;
    state.sync_ops_ui();
    let cached = |state: &State| model::find_by_name(&state.world, "Rough").and_then(|e| model::toolpath_of(&state.world, &e));
    let original_path = cached(&state).expect("generated path");
    assert!(!original_path.path.moves.is_empty());
    let initial = live(&state, "Rough").params;
    if let OpParams::Pocket { feed, .. } = &mut state.op_ui.params {
        *feed = 137.0;
    }
    let pending = state.op_ui.params.clone();
    assert_ne!(initial, pending);
    run(&mut state, CommandKind::DeleteOperation("Rough".into()));
    assert!(model::find_by_name(&state.world, "Rough").is_none());
    run(&mut state, CommandKind::Undo);
    open(&mut state, "Rough");
    assert_eq!(live(&state, "Rough").params, initial);
    assert_eq!(cached(&state), Some(original_path.clone()), "Undo restores the applied toolpath");
    assert_eq!(state.op_ui.params, pending, "Undo restores the unapplied values");
    assert!(state.has_page_edits());
    run(&mut state, CommandKind::Redo);
    assert!(model::find_by_name(&state.world, "Rough").is_none());
    run(&mut state, CommandKind::Undo);
    open(&mut state, "Rough");
    assert_eq!(state.op_ui.params, pending);
    assert_eq!(cached(&state), Some(original_path));
    assert!(state.has_page_edits());
}

/// The delete of the Browser and the page's own name (`delete_by_name`) keeps
/// the edits of the page with its history step, as the delete of the page does.
#[test]
fn undo_of_a_delete_by_name_brings_the_edits_back_too() {
    let mut state = two_pockets();
    open(&mut state, "Rough");
    type_stepdown(&mut state, 2.5);
    let pending = state.op_ui.params.clone();
    assert!(state.has_page_edits());
    run(&mut state, CommandKind::DeleteByName("Rough".into()));
    assert!(model::find_by_name(&state.world, "Rough").is_none());
    run(&mut state, CommandKind::Undo);
    open(&mut state, "Rough");
    assert_eq!(state.op_ui.params, pending, "Undo restores the unapplied values");
    assert!(state.has_page_edits());
}
