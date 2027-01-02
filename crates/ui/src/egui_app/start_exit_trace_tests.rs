//! The Trace, Engrave and Chamfer Start and Exit rows (#3325, O12), driven
//! through the real page code: both rows sit on the tab where they said
//! "Not taken" before, typed in model X and Y; Type X Y seeds a point,
//! Automatic puts the automatic choice back, and Apply commits through the
//! command history - undo included.
//! Provenance: our own page law; no vendor material consulted.

use super::*;

use crate::egui_app::op_tabs::has_section;
use crate::egui_app::start_exit_rows::NOT_TAKEN;

fn check_chain_kind_states_and_clears_start_and_exit(label: &str, tool: &str) {
    let params = crate::operations::retype(&face(), kind(label));
    let ty = params.kind();
    let mut state = crate::egui_app::dialog_tests::opened_with(params, tool);
    state.op_tab = if has_section(ty, SEC_LEADS) { SEC_LEADS } else { SEC_GEO };
    let mut harness = page(state);
    harness.run();
    for g in [START_GROUP, EXIT_GROUP] {
        assert_eq!(harness.query_all_by_label(g).count(), 1, "{label} has the {g} group one time");
    }
    assert_eq!(automatic_rows(&harness), 2, "{label}: both rows start automatic");
    assert_eq!(harness.query_all_by_label_contains(NOT_TAKEN).count(), 0, "{label} takes both picks");
    for r in ["Start X", "Start Y", "Exit X", "Exit Y", AUTOMATIC] {
        assert!(harness.query_by_label(r).is_none(), "{label}: {r} waits for a point");
    }
    assert_eq!(draft(&harness), (None, None), "{label}: drawing the tab writes no point");

    button_on(&harness, START_GROUP, TYPE).click();
    harness.run();
    button_on(&harness, EXIT_GROUP, TYPE).click();
    harness.run();
    assert!(same(draft(&harness).0, 0.0, 0.0) && same(draft(&harness).1, 0.0, 0.0), "{label}: each Type X Y seeds its point");
    for r in ["Start X", "Start Y", "Exit X", "Exit Y"] {
        assert!(harness.query_by_label(r).is_some(), "{label}: {r} is on the page");
    }
    assert_eq!(harness.query_all_by_label(AUTOMATIC).count(), 2, "{label}: each point can go back");
    assert_eq!(live(harness.state()), (None, None), "{label}: the world waits for Apply");

    harness.get_by_label("Apply").click();
    harness.run();
    harness.state_mut().drain_actions();
    assert!(same(live(harness.state()).0, 0.0, 0.0) && same(live(harness.state()).1, 0.0, 0.0), "{label}: Apply stores both picks");
    button_on(&harness, EXIT_GROUP, AUTOMATIC).click();
    harness.run();
    assert_eq!(draft(&harness).1, None, "{label}: Automatic restores the automatic exit");
    assert!(same(draft(&harness).0, 0.0, 0.0), "{label}: the start stays");
    let st = harness.state_mut();
    assert!(st.history.undo(&st.world));
    assert_eq!(live(harness.state()), (None, None), "{label}: undo restores the automatic start and exit");
}

#[test]
fn the_trace_states_and_clears_its_start_and_exit() {
    check_chain_kind_states_and_clears_start_and_exit("Trace", "EM-0400-2FL");
}

#[test]
fn the_engrave_states_and_clears_its_start_and_exit() {
    check_chain_kind_states_and_clears_start_and_exit("Engrave", "EM-0400-2FL");
}

#[test]
fn the_chamfer_states_and_clears_its_start_and_exit() {
    check_chain_kind_states_and_clears_start_and_exit("2D Chamfer", "CM-0600-90");
}

/// #3325: the 2D Offset's rows, on its Lead tab, with the viewport pick.
#[test]
fn the_offset_states_and_clears_its_start_and_exit() {
    check_chain_kind_states_and_clears_start_and_exit("2D Offset", "EM-0600-4FL");
    let params = crate::operations::retype(&face(), kind("2D Offset"));
    assert_eq!(crate::start_exit_pick::pick_tab(&params), Some(SEC_LEADS), "the Offset takes a viewport pick");
    let mut state = crate::egui_app::dialog_tests::opened_with(params, "EM-0600-4FL");
    state.op_tab = SEC_LEADS;
    let mut harness = page(state);
    harness.run();
    assert_eq!(harness.query_all_by_label("Pick start").count(), 1);
    assert_eq!(harness.query_all_by_label("Pick exit").count(), 1);
}

/// #3325: the Circular's rows, on its Lead tab, with the viewport pick.
#[test]
fn the_circular_states_and_clears_its_start_and_exit() {
    check_chain_kind_states_and_clears_start_and_exit("Circular", "EM-0600-4FL");
    let params = crate::operations::retype(&face(), kind("Circular"));
    assert_eq!(crate::start_exit_pick::pick_tab(&params), Some(SEC_LEADS), "the Circular takes a viewport pick");
    let mut state = crate::egui_app::dialog_tests::opened_with(params, "EM-0600-4FL");
    state.op_tab = SEC_LEADS;
    let mut harness = page(state);
    harness.run();
    assert_eq!(harness.query_all_by_label("Pick start").count(), 1);
    assert_eq!(harness.query_all_by_label("Pick exit").count(), 1);
}

/// #3325: the 2D Pocket's rows, on its Lead tab, with the viewport pick.
#[test]
fn the_pocket_states_and_clears_its_start_and_exit() {
    check_chain_kind_states_and_clears_start_and_exit("2D Pocket", "EM-0600-4FL");
    let params = crate::operations::retype(&face(), kind("2D Pocket"));
    assert_eq!(crate::start_exit_pick::pick_tab(&params), Some(SEC_LEADS), "the Pocket takes a viewport pick");
    let mut state = crate::egui_app::dialog_tests::opened_with(params, "EM-0600-4FL");
    state.op_tab = SEC_LEADS;
    let mut harness = page(state);
    harness.run();
    assert_eq!(harness.query_all_by_label("Pick start").count(), 1);
    assert_eq!(harness.query_all_by_label("Pick exit").count(), 1);
}
