//! #6383: a threading insert as wide as the pitch or wider shows at edit
//! time. The Pitch row of the Passes tab says the state word "Insert too
//! wide" while the page draft holds the pair, and the Issues card holds the
//! reason once Apply commits it, with the Choose-tool fix. Every test types
//! into the real Pitch field; the state words and rows follow it.
//! Gate map: covers ui::egui_app::turning_more_page (the Pitch row's word),
//! ui::egui_app::issues_card::thread_fit_rows and camcraft_app::operation
//! (thread_fit).
//! Provenance: our own page law; no vendor material consulted.

use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::commands::{AddTool, ChangeTool, CreateOperation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::egui_app::dialog_tests::page;
use super::{edit_number, threading};
use crate::egui_app::issues_card::rows::{self, Fix, Level};
use crate::egui_app::issues_card::thread_fit_rows::ThreadFitRows;
use crate::state::{CommandKind, State, UiTarget};

const WORD: &str = "Insert too wide";

/// A lathe, bar stock, a threading insert `width` wide and one threading op
/// "Op" (pitch 2.0), opened on the Passes tab.
fn opened(width: f64) -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::LoadBuiltinMachine("Lathe".to_string()));
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Cylinder { diameter: 12.0, height: 56.0 },
        pos: [0.0, 0.0, -16.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    let mut td = catalog().into_iter().find(|(n, _)| *n == "TD-1732-60").map(|(_, t)| t).expect("catalog insert");
    td.width = width;
    state.history.execute(&state.world, AddTool::new(&state.world, "TD-1732-60", td).expect("tool"));
    state.history.execute(
        &state.world,
        CreateOperation::new(&state.world, "Op", "TD-1732-60", camcraft_app::operation::SrcRef::Stock, threading())
            .expect("operation"),
    );
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    state.op_tab = crate::egui_app::op_tabs::SEC_PASSES;
    state
}

fn thread_rows(state: &State) -> Vec<rows::IssueRow> {
    rows::collect(state).into_iter().filter(|r| r.operation() == Some("Op") && r.cause.contains("does not fit")).collect()
}

fn apply(h: &mut crate::egui_app::test_harness::Harness<'static, State>) {
    h.get_by_label("Apply").click();
    h.run();
    h.state_mut().drain_actions();
    h.run();
}

#[test]
fn a_pitch_the_insert_is_wider_than_shows_the_word_then_the_reason_on_the_card() {
    let mut h = page(opened(1.2));
    h.run();
    assert!(h.query_by_label(WORD).is_none(), "1.2 insert on the 2.0 pitch fits: no word");
    assert!(thread_rows(h.state()).is_empty(), "and no row");
    edit_number(&mut h, "Pitch", "1.0");
    assert!(h.query_by_label(WORD).is_some(), "1.2 insert on a typed 1.0 pitch: the word, before Apply");
    assert!(thread_rows(h.state()).is_empty(), "the card follows the committed op, not the draft");
    apply(&mut h);
    let found = thread_rows(h.state());
    assert_eq!(found.len(), 1, "one row after Apply: {found:?}");
    assert_eq!(found[0].level, Level::Review);
    assert_eq!(found[0].fix, Fix::ChooseTool("Op".into()), "the link is the tool choice");
    assert!(found[0].cause.contains("Generate refuses"), "{}", found[0].cause);
    assert!(found[0].key().starts_with("Choose tool:Op:Review:"), "the shared key shape: {}", found[0].key());
    assert!(h.query_by_label(WORD).is_some(), "the word stays after Apply");
    // Fix the pitch: the word and the row both go, and the cache drops the row.
    edit_number(&mut h, "Pitch", "2.0");
    assert!(h.query_by_label(WORD).is_none(), "a fitting draft shows no word");
    apply(&mut h);
    assert!(thread_rows(h.state()).is_empty(), "the fixed pair leaves no row");
}

#[test]
fn a_deleted_operation_and_a_new_document_leave_no_cache_entry() {
    let mut h = page(opened(1.2));
    h.run();
    edit_number(&mut h, "Pitch", "1.0");
    apply(&mut h);
    assert_eq!(thread_rows(h.state()).len(), 1);
    assert_eq!(h.state().checks_cache.thread_fit.len(), 1, "one entry for the one threading op");
    let st = h.state_mut();
    st.pending.push_back(CommandKind::DeleteOperation("Op".into()));
    st.drain_actions();
    assert!(thread_rows(h.state()).is_empty(), "a deleted operation leaves no row");
    assert_eq!(h.state().checks_cache.thread_fit.len(), 0, "and no entry");
    // A document that is opened later: the world is replaced and nothing stays.
    let st = h.state_mut();
    st.world = camcraft_app::world::new_world();
    st.doc_version += 1;
    assert!(thread_rows(h.state()).is_empty());
    assert_eq!(h.state().checks_cache.thread_fit.len(), 0);
}

#[test]
fn a_narrow_insert_shows_nothing() {
    let mut h = page(opened(0.4));
    h.run();
    edit_number(&mut h, "Pitch", "1.0");
    assert!(h.query_by_label(WORD).is_none(), "0.4 insert on a 1.0 pitch: no word");
    apply(&mut h);
    assert!(thread_rows(h.state()).is_empty(), "and no row");
}

#[test]
fn the_row_is_built_once_per_edit_revision() {
    let mut h = page(opened(1.2));
    h.run();
    edit_number(&mut h, "Pitch", "1.0");
    apply(&mut h);
    assert_eq!(thread_rows(h.state()).len(), 1);
    let before = ThreadFitRows::builds();
    for _ in 0..10 {
        // The card and the pill collect on every frame; a still frame builds nothing.
        assert_eq!(thread_rows(h.state()).len(), 1);
    }
    assert_eq!(ThreadFitRows::builds(), before, "still frames build no row");
    assert_eq!(h.state().checks_cache.thread_fit.len(), 1);
    // A changed input builds once: the tool's width follows the key, not the edit revision.
    edit_number(&mut h, "Pitch", "2.0");
    apply(&mut h);
    assert!(thread_rows(h.state()).is_empty());
    assert_eq!(ThreadFitRows::builds(), before + 1, "one changed input, one build");
}

#[test]
fn a_regrind_of_the_insert_changes_the_row_through_the_tool_width() {
    let mut h = page(opened(1.2));
    h.run();
    edit_number(&mut h, "Pitch", "1.0");
    apply(&mut h);
    assert_eq!(thread_rows(h.state()).len(), 1);
    let before = ThreadFitRows::builds();
    let st = h.state_mut();
    let mut narrow = camcraft_app::model::find_by_name(&st.world, "TD-1732-60")
        .and_then(|e| camcraft_app::model::tool_of(&st.world, &e))
        .expect("the insert");
    narrow.width = 0.4;
    st.history.execute(&st.world, ChangeTool::new(&st.world, "TD-1732-60", narrow).expect("a sane insert"));
    assert!(thread_rows(h.state()).is_empty(), "a narrow re-grind: the row goes");
    assert_eq!(ThreadFitRows::builds(), before + 1, "one changed tool, one build");
}

#[test]
fn a_changed_tolerance_changes_the_row_by_itself() {
    // 0.92 insert on a 1.0 pitch: too wide at 0.05 tolerance (limit 0.90), fits at 0.01 (limit 0.98).
    let mut h = page(opened(0.92));
    h.run();
    edit_number(&mut h, "Pitch", "1.0");
    apply(&mut h);
    assert_eq!(thread_rows(h.state()).len(), 1);
    let before = ThreadFitRows::builds();
    edit_number(&mut h, "Tolerance", "0.01");
    apply(&mut h);
    assert!(thread_rows(h.state()).is_empty(), "the looser tolerance fits the insert");
    assert_eq!(ThreadFitRows::builds(), before + 1, "the tolerance alone rebuilt the entry");
}

#[test]
fn still_frames_build_nothing_with_or_without_a_row() {
    for (width, rows) in [(1.2, 1), (0.4, 0)] {
        let mut h = page(opened(width));
        h.run();
        edit_number(&mut h, "Pitch", "1.0");
        apply(&mut h);
        assert_eq!(thread_rows(h.state()).len(), rows);
        let before = ThreadFitRows::builds();
        for _ in 0..20 {
            assert_eq!(thread_rows(h.state()).len(), rows);
        }
        h.run_steps(5);
        assert_eq!(ThreadFitRows::builds(), before, "width {width}: no entry is built or rebuilt on a still frame");
    }
}

#[test]
fn picking_another_insert_moves_the_word() {
    let mut state = opened(1.2);
    let mut narrow = catalog().into_iter().find(|(n, _)| *n == "TD-0866-60").map(|(_, t)| t).expect("catalog insert");
    narrow.width = 0.4;
    state.history.execute(&state.world, AddTool::new(&state.world, "TD-0866-60", narrow).expect("tool"));
    let mut h = page(state);
    h.run();
    edit_number(&mut h, "Pitch", "1.0");
    apply(&mut h);
    assert!(h.query_by_label(WORD).is_some(), "the 1.2 insert is too wide for the 1.0 pitch");
    assert_eq!(thread_rows(h.state()).len(), 1);
    // The Tool combo of the page: named by its row, role ComboBox.
    let combo = h
        .query_all_by_role(egui::accesskit::Role::ComboBox)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l.contains("Tool")))
        .expect("the Tool combo");
    combo.click();
    h.run();
    h.get_by_label("TD-0866-60").click();
    h.run();
    // The pick is an edit of the page (flow slice 19); Apply commits it.
    apply(&mut h);
    h.state_mut().drain_actions();
    h.run();
    assert!(h.query_by_label(WORD).is_none(), "the narrow insert fits: the word follows the picked tool");
    assert!(thread_rows(h.state()).is_empty(), "and the row goes with the committed tool");
}
