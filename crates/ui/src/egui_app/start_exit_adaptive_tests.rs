//! The 2D Adaptive's Start row (#3327, O12): typed in model X and Y,
//! committed through the history; its Exit point says it is not taken yet.
//! A module of `start_exit_tests`.
//! Provenance: our own page tests (`start_exit_tests`); no vendor material.

use super::*;

#[test]
fn the_adaptive_lead_tab_takes_a_start_and_says_the_exit_is_not_taken() {
    let mut state = opened(crate::operations::retype(&face(), kind("2D Adaptive")));
    state.op_tab = SEC_LEADS;
    let mut harness = page(state);
    harness.run();
    assert!(harness.query_by_label(START_GROUP).is_some() && harness.query_by_label(EXIT_GROUP).is_some());
    assert_eq!(automatic_rows(&harness), 1, "the start is automatic on a new Adaptive");
    // The exit says why it is not taken, by name; the start does not.
    assert_eq!(harness.query_all_by_label_contains(super::super::NOT_TAKEN).count(), 1, "only the exit is not taken");
    assert!(harness.query_by_label("Exit X").is_none(), "no exit row");
    assert_eq!(draft(&harness), (None, None), "drawing the tab writes no point");

    button_on(&harness, START_GROUP, TYPE).click();
    harness.run();
    assert!(same(draft(&harness).0, 0.0, 0.0), "Type X Y seeds the origin: {:?}", draft(&harness));
    assert!(harness.query_by_label("Start X").is_some() && harness.query_by_label("Start Y").is_some());
    assert!(harness.query_by_label("Pick start").is_some(), "the viewport pick is offered");
    harness.get_by_label("Apply").click();
    harness.run();
    harness.state_mut().drain_actions();
    assert!(same(live(harness.state()).0, 0.0, 0.0), "Apply committed it: {:?}", live(harness.state()));
    let st = harness.state_mut();
    assert!(st.history.undo(&st.world));
    assert_eq!(live(harness.state()), (None, None), "Ctrl+Z puts the automatic entry back");
}
