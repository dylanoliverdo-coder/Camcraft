//! #6300 (UI audit #6292, group B): an operation page whose draft the door
//! will refuse on Apply shows a state word ("Apply will be refused - see
//! Issues") on the page and on the Apply hover; the reason is a row of the
//! Issues card. A draft with no refusal, and an unchanged draft, add no row.
//! Provenance: our own tests over our own UI; no HSMWorks material.
//!
//! Gate map: covers ui::egui_app::issues_card (apply_reasons) and
//! ui::egui_app::op_page (actions).

use crate::egui_app::dialog_tests::{face, opened, page};
use crate::egui_app::issues_card::rows::{Fix, IssueRow, Level, collect};
use crate::egui_app::issues_card::{self, apply_reasons};
use crate::state::{CommandKind, State, UiTarget};
use camcraft_app::{model, operation::OpParams};
use egui_kittest::kittest::Queryable;

#[test]
fn a_refused_draft_shows_the_word_and_the_reason_is_an_issues_row() {
    let mut st = opened(face());
    let name = st.op_ui.name.clone();
    // Unchanged: no row.
    assert!(collect(&st).iter().all(|r| !r.cause.contains("Apply will be refused")), "{:?}", collect(&st));
    // A usable edit: no row.
    if let OpParams::Face { stepover, .. } = &mut st.op_ui.params {
        *stepover = 2.0;
    }
    assert!(collect(&st).iter().all(|r| !r.cause.contains("Apply will be refused")));
    // A value that the door refuses.
    if let OpParams::Face { plunge_feed, .. } = &mut st.op_ui.params {
        *plunge_feed = -5.0;
    }
    let rows = collect(&st);
    let row = rows.iter().find(|r| r.cause.contains("Apply will be refused")).unwrap_or_else(|| panic!("{rows:?}"));
    assert!(row.cause.contains("plunge feed"), "the row names the field: {}", row.cause);
    assert_eq!((row.level, &row.fix), (Level::Failed, &Fix::Open(name)));
    let reason = crate::feedback::apply_refusal(None, &st.op_ui.params).expect("a reason");

    let mut h = page(st);
    h.run();
    assert!(h.query_by_label(crate::feedback::APPLY_REFUSED).is_some(), "the page shows the state word");
    assert!(h.query_by_label_contains("plunge feed").is_none(), "the reason is not on the page");
    assert!(h.query_by_label(&format!("Apply will be refused: {reason}")).is_none());
}

fn refusal_rows(st: &State) -> Vec<IssueRow> {
    collect(st).into_iter().filter(|row| row.cause.contains(": Apply will be refused:")).collect()
}

fn assert_refusal(st: &State, name: &str, field: &str) -> IssueRow {
    let rows = refusal_rows(st);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let row = rows.into_iter().next().expect("the draft refusal");
    assert_eq!(row.operation(), Some(name));
    assert_eq!(row.fix, Fix::Open(name.into()));
    assert!(row.cause.contains(&format!("check {field} -")), "{}", row.cause);
    row
}

fn set_plunge_feed(st: &mut State, value: f64) {
    let OpParams::Face { plunge_feed, .. } = &mut st.op_ui.params else {
        panic!("expected a Face draft");
    };
    *plunge_feed = value;
}

fn open_operation(st: &mut State, name: &str) {
    issues_card::apply(st, Fix::Open(name.into()));
    st.drain_actions();
    st.sync_ops_ui();
    assert_eq!(st.op_ui.name, name);
}

#[test]
fn correcting_or_closing_a_draft_retires_its_row() {
    let mut st = opened(face());
    set_plunge_feed(&mut st, -1.0);
    assert_refusal(&st, "Op", "plunge feed");
    set_plunge_feed(&mut st, 0.0);
    assert_refusal(&st, "Op", "plunge feed");
    set_plunge_feed(&mut st, 1.0);
    assert!(refusal_rows(&st).is_empty(), "the corrected edit is still pending");

    set_plunge_feed(&mut st, -5.0);
    assert_refusal(&st, "Op", "plunge feed");
    // Close applies the edits; the document refuses them, so the page stays.
    st.close_operation_editor("Op");
    st.drain_actions();
    st.sync_ops_ui();
    assert_eq!(st.pane_target(), UiTarget::Operation("Op".into()));
    assert_refusal(&st, "Op", "plunge feed");
    st.discard_page_edits();
    assert!(refusal_rows(&st).is_empty(), "discarding drops the draft");
    open_operation(&mut st, "Op");
    assert_eq!(st.op_ui.params, face());
    assert!(refusal_rows(&st).is_empty(), "reopening mirrors the committed values");
}

#[test]
fn consecutive_refusals_follow_the_open_operation_and_current_reason() {
    let mut st = opened(face());
    let entity = model::find_by_name(&st.world, "Op").expect("first operation");
    let operation = model::operation_of(&st.world, &entity).expect("first operation");
    st.run(CommandKind::PasteOperation { name: "Copy".into(), operation, needs_review: Vec::new(), open: Default::default() });
    open_operation(&mut st, "Op");
    set_plunge_feed(&mut st, -5.0);
    assert_refusal(&st, "Op", "plunge feed");

    // Leaving applies the edits; the document refuses them, so the page stays.
    issues_card::apply(&mut st, Fix::Open("Copy".into()));
    assert!(refusal_rows(&st).is_empty(), "the first draft cannot belong to Copy");
    st.drain_actions();
    st.sync_ops_ui();
    assert_eq!(st.pane_target(), UiTarget::Operation("Op".into()));
    st.discard_page_edits();
    issues_card::apply(&mut st, Fix::Open("Copy".into()));
    st.drain_actions();
    st.sync_ops_ui();
    let OpParams::Face { feed, .. } = &mut st.op_ui.params else {
        panic!("expected the copied Face draft");
    };
    *feed = -5.0;
    assert_refusal(&st, "Copy", "feed");
    st.discard_page_edits();
    open_operation(&mut st, "Op");
    assert!(refusal_rows(&st).is_empty(), "the first draft was discarded");

    open_operation(&mut st, "Copy");
    set_plunge_feed(&mut st, -5.0);
    assert_refusal(&st, "Copy", "plunge feed");
    st.run(CommandKind::Undo);
    assert!(model::find_by_name(&st.world, "Copy").is_none());
    assert!(refusal_rows(&st).is_empty(), "undo removes the copied operation");
    st.run(CommandKind::Redo);
    assert_eq!(st.pane_target(), UiTarget::Operation("Copy".into()));
    assert!(refusal_rows(&st).is_empty(), "redo cannot revive the old draft");
}

#[test]
fn delete_undo_restores_the_pending_draft_and_its_live_refusal() {
    let mut st = opened(face());
    set_plunge_feed(&mut st, -5.0);
    let pending = st.op_ui.params.clone();
    let before = assert_refusal(&st, "Op", "plunge feed");
    st.run(CommandKind::DeleteOperation("Op".into()));
    assert!(refusal_rows(&st).is_empty(), "the operation is deleted");
    st.run(CommandKind::Undo);
    assert_eq!(st.pane_target(), UiTarget::Operation("Op".into()));
    assert_eq!(assert_refusal(&st, "Op", "plunge feed"), before, "undo restores the draft and its current refusal");
    st.sync_ops_ui();
    assert_eq!(st.op_ui.params, pending, "unapplied values are restored");
    let restored = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("restored operation");
    assert_eq!(restored.params, face(), "the invalid draft has not been applied");
    assert_refusal(&st, "Op", "plunge feed");
    st.run(CommandKind::Redo);
    assert!(refusal_rows(&st).is_empty(), "redo removes the operation again");
}

#[test]
fn a_reason_on_another_operation_does_not_hide_the_draft_refusal() {
    let mut st = opened(face());
    set_plunge_feed(&mut st, -5.0);
    let row = assert_refusal(&st, "Op", "plunge feed");
    let reason = row.cause.strip_prefix("Op: Apply will be refused: ").expect("draft reason");
    let other = IssueRow {
        level: Level::Failed,
        cause: format!("Copy: {reason}"),
        fix: Fix::Open("Copy".into()),
        op: Some("Copy".into()),
        say: Default::default(),
    };
    let mut rows = vec![other.clone()];
    apply_reasons::collect(&st, &mut rows);
    assert_eq!(rows, vec![other, row.clone()]);

    let same = IssueRow {
        level: Level::Failed,
        cause: format!("Op: {reason}"),
        fix: Fix::Open("Op".into()),
        op: Some("Op".into()),
        say: Default::default(),
    };
    let mut rows = vec![same.clone()];
    apply_reasons::collect(&st, &mut rows);
    assert_eq!(rows, vec![same]);
}
