//! A turn of the part and an edit of the page in one frame, in each order: a
//! place belongs to the part as it lay when the user made it.
//! Gate map: covers ui::op_draft, ui::hole_pick, ui::mcp_host.
//! Provenance: our own page law. The plate has holes at X15 Y3 and X-15 Y-3;
//! half a turn about the origin turns the sign of X and Y.

use camcraft_app::geo2d::Point2;
use camcraft_app::operation::{OpParams, OpType, Tilt};
use camcraft_app::setup_turn::TurnPivot;

use super::turn_doors::{agent, ask, drill, milled};
use super::{live, open};
use crate::state::{CommandKind, State, UiTarget};

const HOLES: [(f64, f64); 2] = [(-15.0, -3.0), (15.0, 3.0)];

fn half_turn() -> CommandKind {
    CommandKind::TurnPart { setup: "Setup1".into(), angles: [0.0, 0.0, 180.0], pivot: TurnPivot::WcsOrigin }
}

fn agent_half_turn(st: &mut State) {
    agent(st, "turn_part", serde_json::json!({ "setup": "Setup1", "deg": [0.0, 0.0, 180.0] }));
}

fn one_hole(params: &OpParams, x: f64, y: f64, feed: f64, what: &str) {
    let OpParams::Drill { holes, plunge_feed, .. } = params else { panic!("a drill") };
    assert_eq!((holes.len(), *plunge_feed), (1, feed), "{what}: {holes:?}");
    assert!((holes[0].xy.x - x).hypot(holes[0].xy.y - y) < 1e-6, "{what}: must be X{x} Y{y}, is {holes:?}");
}

/// The user takes the left hole off and types a feed.
fn keep_the_right_hole(st: &mut State) {
    let OpParams::Drill { holes, plunge_feed, .. } = &mut st.op_ui.params else { panic!("a drill") };
    holes.remove(0);
    *plunge_feed = 137.0;
}

/// Properties is hidden, so no page draws between the turn and the click on
/// Setups. The hole that the user took off does not come back.
#[test]
fn a_hidden_page_lands_once_and_brings_no_hole_back() {
    let mut st = drill(HOLES);
    open(&mut st, "Cut");
    keep_the_right_hole(&mut st);
    (st.properties_shown, st.panels_open.properties) = (false, false);
    agent_half_turn(&mut st);
    crate::actions::target(&mut st, UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings));
    for drain in 0..3 {
        st.drain_actions();
        one_hole(&live(&st, "Cut").params, -15.0, -3.0, 137.0, &format!("stored, drain {drain}"));
        assert!(!st.has_page_edits(), "drain {drain}: nothing is left to apply");
    }
}

/// The page is left with its edits, and the turn goes back before they land:
/// the mirror of the page is the document, and no edit of its own.
#[test]
fn a_page_that_was_left_is_a_mirror_when_its_edits_land() {
    let mut st = drill(HOLES);
    st.run(half_turn());
    open(&mut st, "Cut");
    keep_the_right_hole(&mut st);
    crate::actions::target(&mut st, UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings));
    st.park_left_page();
    st.run(CommandKind::Undo);
    for drain in 0..3 {
        st.drain_actions();
        one_hole(&live(&st, "Cut").params, 15.0, 3.0, 137.0, &format!("stored, drain {drain}"));
        one_hole(&st.op_ui.params, 15.0, 3.0, 137.0, &format!("mirror, drain {drain}"));
    }
}

/// Undo and the Remove button in one frame, on a page without edits. Turned,
/// the left hole is at X15 Y3; it goes, and the right one stays at X15 Y3.
#[test]
fn a_remove_that_waits_behind_an_undo_takes_the_hole_of_the_click() {
    let mut st = drill(HOLES);
    st.run(half_turn());
    open(&mut st, "Cut");
    st.pending.push_back(CommandKind::Undo);
    crate::hole_pick::remove_at(&mut st, "Cut", 0);
    st.drain_actions();
    st.sync_ops_ui();
    let feed = match live(&st, "Cut").params { OpParams::Drill { plunge_feed, .. } => plunge_feed, _ => panic!("a drill") };
    one_hole(&live(&st, "Cut").params, 15.0, 3.0, feed, "stored");
    one_hole(&st.op_ui.params, 15.0, 3.0, feed, "page");
    assert!(!st.has_page_edits());
}

fn ends(params: &OpParams) -> [f64; 4] {
    let OpParams::Slot { a, b, .. } = params else { panic!("a slot") };
    [a.x, a.y, b.x, b.y]
}

fn near(got: [f64; 4], want: [f64; 4]) {
    assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-9), "must be {want:?}, is {got:?}");
}

/// A number stands typed in its field when an agent turns the part: the field
/// gives its number first, and then the part turns with it.
#[test]
fn a_turn_waits_for_the_number_that_is_typed() {
    let mut st = milled(OpType::Slot);
    open(&mut st, "Cut");
    (st.op_page.typing, st.op_page.typing_here) = (true, true);
    let answer = ask(&mut st, "turn_part", serde_json::json!({ "setup": "Setup1", "deg": [0.0, 0.0, 180.0] }));
    st.drain_actions();
    assert!(answer.try_recv().is_err() && st.op_page.end_typing, "the call waits for the field");
    near(ends(&live(&st, "Cut").params), [-10.0, 6.0, 10.0, 6.0]);
    // The field ends: its number is in the draft.
    let OpParams::Slot { b, .. } = &mut st.op_ui.params else { panic!("a slot") };
    *b = Point2::new(20.0, 6.0);
    (st.op_page.typing, st.op_page.typing_here, st.op_page.end_typing) = (false, false, false);
    st.drain_actions();
    assert!(answer.try_recv().is_ok(), "answered");
    near(ends(&live(&st, "Cut").params), [10.0, -6.0, -10.0, -6.0]);
    near(ends(&st.op_ui.params), [10.0, -6.0, -20.0, -6.0]);
}

/// The stored slot is in a tilted plane, which stays as the setup turns. The
/// page took the tilt off: its slot is on the part, and turns with it.
#[test]
fn a_page_without_the_stored_tilt_turns_as_an_upright_one() {
    let mut st = milled(OpType::Slot);
    let mut params = live(&st, "Cut").params;
    *params.tilt_slot().unwrap() = Some(Tilt { a_deg: 0.0, b_deg: 0.0, origin: [0.0; 3], basis_version: 1 });
    st.run(CommandKind::EditOperationParams { name: "Cut".into(), params });
    open(&mut st, "Cut");
    assert!(st.op_ui.params.tilt().is_some(), "{}", *st.status);
    *st.op_ui.params.tilt_slot().unwrap() = None;
    let OpParams::Slot { b, .. } = &mut st.op_ui.params else { panic!("a slot") };
    *b = Point2::new(20.0, 6.0);
    agent_half_turn(&mut st);
    st.sync_ops_ui();
    near(ends(&live(&st, "Cut").params), [-10.0, 6.0, 10.0, 6.0]);
    assert!(st.op_ui.params.tilt().is_none());
    near(ends(&st.op_ui.params), [10.0, -6.0, -20.0, -6.0]);
}

/// Undo, then Apply, in one frame: the edit lands where the part lies now, and
/// the open page has nothing left to apply.
#[test]
fn an_apply_behind_an_undo_lands_once() {
    let mut st = drill(HOLES);
    st.run(half_turn());
    open(&mut st, "Cut");
    keep_the_right_hole(&mut st);
    st.pending.push_back(CommandKind::Undo);
    st.apply_operation_params("Cut");
    for drain in 0..3 {
        st.drain_actions();
        one_hole(&live(&st, "Cut").params, 15.0, 3.0, 137.0, &format!("stored, drain {drain}"));
        one_hole(&st.op_ui.params, 15.0, 3.0, 137.0, &format!("page, drain {drain}"));
        assert!(!st.has_page_edits(), "drain {drain}");
    }
}

/// Undo and "Detect holes" in one frame, on a plate that is not symmetric: the
/// list is of the part as it lies after the undo.
#[test]
fn a_detection_behind_an_undo_reads_the_holes_again() {
    let mut st = drill([(-17.0, 3.0), (14.0, 1.0)]);
    st.run(half_turn());
    open(&mut st, "Cut");
    st.pending.push_back(CommandKind::Undo);
    st.detect_holes("Cut");
    st.drain_actions();
    st.sync_ops_ui();
    for params in [&live(&st, "Cut").params, &st.op_ui.params] {
        let OpParams::Drill { holes, .. } = params else { panic!("a drill") };
        assert_eq!(holes.len(), 2, "{holes:?}");
        for (x, y) in [(-17.0, 3.0), (14.0, 1.0)] {
            assert!(holes.iter().any(|h| (h.xy.x - x).hypot(h.xy.y - y) < 1e-6), "no hole at X{x} Y{y}: {holes:?}");
        }
    }
    assert!(st.pending.is_empty() && !st.has_page_edits());
}

/// The look of the page at the document is a net too: the page follows before it
/// is merged.
#[test]
fn the_look_of_the_page_takes_a_missed_turn_along() {
    use camcraft_app::commands::AlignPartToSetup;
    let mut st = drill(HOLES);
    open(&mut st, "Cut");
    keep_the_right_hole(&mut st);
    st.execute_edit(AlignPartToSetup::turn_by(&st.world, "Setup1", [0.0, 0.0, 180.0], TurnPivot::WcsOrigin).unwrap());
    st.sync_ops_ui();
    one_hole(&st.op_ui.params, -15.0, -3.0, 137.0, "page");
}

/// The page is left with a place that cannot follow. "1 edit applied" comes later
/// in the same frame, and the user still reads what was lost.
#[test]
fn a_loss_on_a_page_that_was_left_is_said_beside_what_was_applied() {
    let mut st = drill(HOLES);
    st.run(half_turn());
    open(&mut st, "Cut");
    let OpParams::Drill { holes, plunge_feed, .. } = &mut st.op_ui.params else { panic!("a drill") };
    // No hole of the part is here.
    holes[0].xy.x += 2.0;
    *plunge_feed = 137.0;
    crate::actions::target(&mut st, UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings));
    st.park_left_page();
    st.run(CommandKind::Undo);
    st.drain_actions();
    assert!(st.status.contains("were dropped") && st.status.contains("applied"), "{}", *st.status);
}
