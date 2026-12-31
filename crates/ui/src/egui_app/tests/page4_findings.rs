//! Issues rows and their buttons, each with the road that it walks: a button
//! that opens another operation applies the edits of this one; Show move in a view that
//! does not draw the path; a chip load refusal beside an advisory finding;
//! what the simulation leaves out; a dependency row for an operation that
//! never generated.
//! Gate map: covers ui::state_sync (generate_operation), ui::egui_app::issues_card (apply, rows,
//! op_rows, suppressed_rows) and ui::play_precalc (skipped_note).
//! Provenance: our own tests; no HSMWorks material involved.

use super::*;
use crate::egui_app::issues_card::rows::{Fix, collect};
use crate::state::UiTarget;
use camcraft_app::operation::OpParams;

/// The seed with a second operation, "Contour1 Copy", and the page of the
/// first open.
fn two_operations() -> ShellUi {
    let mut shell = ShellUi::seeded();
    shell.state.copy_operation("Contour1");
    shell.state.paste_operation();
    shell.state.drain_actions();
    assert!(model::find_by_name(&shell.state.world, "Contour1 Copy").is_some());
    crate::actions::target(&mut shell.state, UiTarget::Operation("Contour1".into()));
    shell.state.sync_ops_ui();
    shell
}

fn type_a_plunge_feed(state: &mut crate::state::State, feed: f64) {
    if let OpParams::Contour { plunge_feed, .. } = &mut state.op_ui.params {
        *plunge_feed = feed;
    }
}

fn plunge_feed(params: &OpParams) -> f64 {
    if let OpParams::Contour { plunge_feed, .. } = params { *plunge_feed } else { f64::NAN }
}

/// Show move turns on the eye of the path and of its setup, so
/// the camera never looks into a view that does not draw it.
#[test]
fn show_move_draws_a_path_that_was_hidden() {
    let mut shell = ShellUi::seeded();
    let st = &mut shell.state;
    st.hidden_paths.push("Contour1".into());
    crate::egui_app::issues_card::apply(st, Fix::ShowMove("Contour1".into(), 0));
    st.drain_actions();
    assert!(!st.hidden_paths.iter().any(|h| h == "Contour1"), "the path of the finding is drawn");
    let e = model::find_by_name(&st.world, "Contour1").expect("op");
    assert!(crate::path_overlay::path_shown(st, "Contour1", &e), "and shown");
}

/// Where an advisory finding is listed and the chip load alone
/// stops the post, the row leads with the chip load and opens the page.
#[test]
fn a_chip_load_refusal_beside_an_advisory_does_not_lead_with_the_advisory() {
    use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, SetStock, SetWorkMaterial};
    use camcraft_app::operation::{Height, SrcRef};
    use camcraft_app::schema::Toolpath;
    use camcraft_app::stock::StockShape;
    use camcraft_app::tools::{WorkMaterial, catalog};
    use camcraft_app::verify::Warning;
    let mut st = crate::state::State::new();
    let w = &st.world;
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("tool");
    st.history.execute(w, AddTool::new(w, "EM-0400-2FL", tool).expect("tool"));
    st.history.execute(w, SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    let face = OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
        clearance_z: Height::fixed(25.0), cut_z: Height::fixed(19.5), top_z: Some(Height::fixed(20.0)), stepdown: Some(0.5),
        feed: 16000.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    };
    st.history.execute(w, CreateOperation::new(w, "Face1", "EM-0400-2FL", SrcRef::Stock, face).expect("face"));
    st.history.execute(w, SetWorkMaterial::new(w, Some(WorkMaterial::MildSteel)).expect("material"));
    st.history.execute(w, GenerateOperation::new(w, "Face1").expect("generate"));
    let e = model::find_by_name(w, "Face1").expect("op");
    let tp = model::toolpath_of(w, &e).expect("path");
    e.entity_view(w).set(Toolpath::new(tp.path.clone(), vec![Warning::DrillUndersize { at: 1, hole_mm: 8.0, drill_mm: 6.0 }]));
    st.doc_version += 1;
    let row = collect(&st).into_iter().find(|r| r.operation() == Some("Face1")).expect("the row");
    assert!(row.say.stops, "the chip load stops the post: {row:?}");
    assert_eq!(row.fix, Fix::Open("Face1".into()), "not Choose tool: {row:?}");
    let title = row.say.title.clone().unwrap_or_default();
    assert!(title.contains("Chip load") || title.contains("post refuses"), "{title}");
    assert!(!title.contains("drilled with"), "the advisory does not lead: {title}");
}

/// The run names every operation of the document that it does
/// not play: a suppressed one, one past the size limit, one with no path.
#[test]
fn the_run_names_a_suppressed_operation_and_one_past_the_size_limit() {
    use crate::play_precalc::skipped_note;
    let mut h = crate::egui_app::tests::pane_fold::seeded();
    h.state_mut().state.pending.push_back(CommandKind::SuppressOperation { name: "Contour1".into(), suppressed: true });
    h.run_steps(3);
    let st = &h.state().state;
    let none = camcraft_app::sim::Script::default();
    let note = skipped_note(st, &none).expect("a suppressed operation is left out, and said");
    assert!(note.contains("Contour1 (suppressed)"), "{note}");
    let mut h = crate::egui_app::tests::pane_fold::seeded();
    let st = &h.state_mut().state;
    let cut = camcraft_app::sim::Script { truncated: true, ..Default::default() };
    let note = skipped_note(st, &cut).expect("an operation past the limit is said");
    assert!(note.contains("Contour1 (past the size limit of the timeline)") && !note.contains("no toolpath"), "{note}");
}

/// The button of a finding that has no move of its
/// own opens the page; it does not take the camera to the first cut.
#[test]
fn the_button_of_a_whole_path_finding_opens_the_page_and_does_not_show_a_move() {
    use camcraft_app::schema::Toolpath;
    use camcraft_app::verify::{FallbackCause, Warning};
    let mut shell = ShellUi::seeded();
    let st = &mut shell.state;
    {
        let w = &st.world;
        let e = model::find_by_name(w, "Contour1").expect("op");
        let tp = model::toolpath_of(w, &e).expect("generated");
        e.entity_view(w).set(Toolpath::new(tp.path.clone(), vec![Warning::StrategyFallback { at: 3, areas: 1, cause: FallbackCause::Adaptive }]));
    }
    st.doc_version += 1;
    let row = collect(st).into_iter().find(|r| r.operation() == Some("Contour1")).expect("the row");
    assert_eq!(row.fix, Fix::Open("Contour1".into()), "{row:?}");
}

// ---- Drafts and a document that moves while no operation page is open ----
//
// The draft keeps the values that its page mirrored. It is the user's own
// typing only where it differs from those; it comes back only over the
// stored operation that it was typed over.

fn feed_of(st: &crate::state::State, name: &str) -> f64 {
    let e = model::find_by_name(&st.world, name).expect("op");
    plunge_feed(&model::operation_of(&st.world, &e).expect("op").params)
}

fn step(st: &mut crate::state::State, kind: CommandKind) {
    st.pending.push_back(kind);
    st.drain_actions();
    st.sync_ops_ui();
}

fn open(st: &mut crate::state::State, target: UiTarget) {
    crate::actions::target(st, target);
    st.sync_ops_ui();
}

/// Apply a plunge feed on the open page of "Contour1".
fn apply_feed(st: &mut crate::state::State, feed: f64) {
    type_a_plunge_feed(st, feed);
    st.apply_operation_params("Contour1");
    st.drain_actions();
    st.sync_ops_ui();
}

/// Leave the page of "Contour1" through the Stock page, then come back to it
/// by way of its copy, as a user does.
fn come_back_by_the_copy(st: &mut crate::state::State) {
    open(st, UiTarget::Operation("Contour1 Copy".into()));
    open(st, UiTarget::Operation("Contour1".into()));
}

/// An undone value does not come back: the page that was not touched is not
/// parked as an edit, and Generate does not store it again.
#[test]
fn an_undone_value_stays_undone_after_a_page_that_is_not_an_operation() {
    let mut shell = two_operations();
    let st = &mut shell.state;
    let before = feed_of(st, "Contour1");
    apply_feed(st, 123.0);
    assert!((feed_of(st, "Contour1") - 123.0).abs() < 1e-9);
    open(st, UiTarget::Stock);
    step(st, CommandKind::Undo);
    assert!((feed_of(st, "Contour1") - before).abs() < 1e-9, "the undo took the value away");
    come_back_by_the_copy(st);
    assert!((plunge_feed(&st.op_ui.params) - before).abs() < 1e-9, "the page shows {}", plunge_feed(&st.op_ui.params));
    st.generate_operation("Contour1");
    st.drain_actions();
    assert!((feed_of(st, "Contour1") - before).abs() < 1e-9, "Generate stored {}", feed_of(st, "Contour1"));
}

/// The same with Generate pressed while the stale page is still the draft:
/// the menu's Generate of an operation reads the draft only where it is the
/// user's typing.
#[test]
fn generate_from_the_menu_does_not_store_a_draft_that_is_older_than_the_document() {
    let mut shell = two_operations();
    let st = &mut shell.state;
    let before = feed_of(st, "Contour1");
    apply_feed(st, 123.0);
    open(st, UiTarget::Stock);
    step(st, CommandKind::Undo);
    st.generate_operation("Contour1");
    st.drain_actions();
    assert!((feed_of(st, "Contour1") - before).abs() < 1e-9, "Generate stored {}", feed_of(st, "Contour1"));
}

/// A command from outside (the MCP door) while a page that is not an
/// operation page is open: the page then shows the stored value.
#[test]
fn a_command_from_outside_wins_over_the_page_that_was_left() {
    let mut shell = two_operations();
    let st = &mut shell.state;
    open(st, UiTarget::Stock);
    let mut params = {
        let e = model::find_by_name(&st.world, "Contour1").expect("op");
        model::operation_of(&st.world, &e).expect("op").params
    };
    if let OpParams::Contour { plunge_feed, .. } = &mut params {
        *plunge_feed = 55.0;
    }
    step(st, CommandKind::EditOperationParams { name: "Contour1".into(), params });
    come_back_by_the_copy(st);
    assert!((plunge_feed(&st.op_ui.params) - 55.0).abs() < 1e-9, "{}", plunge_feed(&st.op_ui.params));
    st.generate_operation("Contour1");
    st.drain_actions();
    assert!((feed_of(st, "Contour1") - 55.0).abs() < 1e-9);
}

/// Redo, with the same road.
#[test]
fn a_redone_value_shows_after_a_page_that_is_not_an_operation() {
    let mut shell = two_operations();
    let st = &mut shell.state;
    apply_feed(st, 123.0);
    step(st, CommandKind::Undo);
    open(st, UiTarget::Stock);
    step(st, CommandKind::Redo);
    come_back_by_the_copy(st);
    assert!((plunge_feed(&st.op_ui.params) - 123.0).abs() < 1e-9, "{}", plunge_feed(&st.op_ui.params));
}

/// An undo in another document tab does not touch the page that was left.
#[test]
fn an_undo_in_another_tab_leaves_the_page_of_this_tab_alone() {
    let mut shell = two_operations();
    let st = &mut shell.state;
    let first = st.document_id();
    let before = feed_of(st, "Contour1");
    apply_feed(st, 123.0);
    open(st, UiTarget::Stock);
    st.new_document();
    st.run(CommandKind::Undo);
    assert!(st.activate_document(first));
    assert!((feed_of(st, "Contour1") - 123.0).abs() < 1e-9, "the undo was in the other tab");
    come_back_by_the_copy(st);
    assert!((plunge_feed(&st.op_ui.params) - 123.0).abs() < 1e-9 && (before - 123.0).abs() > 1e-9);
}

/// A typed edit lands when its page is left, as a step of its own: the undo
/// takes that edit back, and the page shows what is stored.
#[test]
fn an_undo_after_a_page_was_left_takes_its_edit_back() {
    let mut shell = two_operations();
    let st = &mut shell.state;
    apply_feed(st, 123.0);
    type_a_plunge_feed(st, 777.0);
    open(st, UiTarget::Stock);
    st.drain_actions();
    assert!((feed_of(st, "Contour1") - 777.0).abs() < 1e-9, "leaving applies the edit: {}", feed_of(st, "Contour1"));
    step(st, CommandKind::Undo);
    open(st, UiTarget::Operation("Contour1".into()));
    assert!((plunge_feed(&st.op_ui.params) - 123.0).abs() < 1e-9, "{}", plunge_feed(&st.op_ui.params));
    assert!(!st.has_page_edits(), "no edit is left on the page");
}

/// The Issues row of a rest-pocket draft is about the page's own typing. A
/// draft that mirrors an operation that has changed since (a command from
/// outside, while a page that is not an operation page was open) gives none.
#[test]
fn a_rest_pocket_row_is_there_as_long_as_the_page_holds_the_edit() {
    use camcraft_app::commands::CreateOperation;
    use camcraft_app::machining2d::{PocketStrategy, RestParams};
    use camcraft_app::operation::{OpType, SrcRef, seed_params};
    let mut shell = two_operations();
    let st = &mut shell.state;
    let tool = {
        let e = model::find_by_name(&st.world, "Contour1").expect("op");
        model::operation_of(&st.world, &e).expect("op").tool
    };
    st.history.execute(&st.world, CreateOperation::new(&st.world, "P1", &tool, SrcRef::Stock, seed_params(OpType::Pocket.ordinal())).expect("pocket"));
    st.doc_version += 1;
    open(st, UiTarget::Operation("P1".into()));
    let rest = RestParams { source: Default::default(), previous_tool_diameter: 8.0, previous_corner_radius: 0.0, previous_stock_to_leave: 0.0, allowance: 0.0 };
    if let OpParams::Pocket { strategy, rest: r, .. } = &mut st.op_ui.params {
        (*strategy, *r) = (PocketStrategy::Adaptive, Some(rest));
    }
    let adaptive = |st: &crate::state::State| collect(st).iter().any(|r| r.cause == camcraft_app::operation::POCKET_ADAPTIVE_RETIRED);
    assert!(adaptive(st), "the typed draft gives its row");
    open(st, UiTarget::Stock);
    let mut params = {
        let e = model::find_by_name(&st.world, "P1").expect("op");
        model::operation_of(&st.world, &e).expect("op").params
    };
    if let OpParams::Pocket { stock_to_leave, .. } = &mut params {
        *stock_to_leave = 0.3;
    }
    step(st, CommandKind::EditOperationParams { name: "P1".into(), params });
    // The document refuses this edit, so the page does not leave (`op_draft`),
    // and its row stays with it; a page that did leave has no row.
    let on_page = st.has_page_edits() && st.pane_target() == UiTarget::Operation("P1".into());
    assert_eq!(adaptive(st), on_page, "{:?}, {}", st.pane_target(), *st.status);
}

/// A button in Issues that opens another operation is a way off the page:
/// the edits of this one are applied, and nothing is said without edits.
#[test]
fn a_button_that_opens_another_operation_applies_the_edits_of_this_one() {
    let mut shell = two_operations();
    let st = &mut shell.state;
    type_a_plunge_feed(st, 777.0);
    crate::egui_app::issues_card::apply(st, Fix::Open("Contour1 Copy".into()));
    st.sync_ops_ui();
    st.drain_window_commands();
    assert!((feed_of(st, "Contour1") - 777.0).abs() < 1e-9, "{}: {}", feed_of(st, "Contour1"), *st.status);
    let mut shell = two_operations();
    let st = &mut shell.state;
    crate::egui_app::issues_card::apply(st, Fix::Open("Contour1 Copy".into()));
    st.drain_window_commands();
    assert!(!st.status.contains("applied"), "nothing was typed: {}", st.status);
}
