//! The Contour page's table and its Delete, moved out of `contour_page` as they
//! were (the 400-line law).
//! Provenance: our own tests; no vendor material.

use super::*;

/// The table of the page names real rows: with a group open, each of its
/// controls is on the card under the label that the table gives.
#[test]
fn the_controls_of_the_table_are_rows_of_their_group() {
    // Rows that another choice shows, and one that is a list of its own.
    const HIDDEN: [&str; 5] = ["Helix radius", "Max ramp angle", "Per-chain overrides", "Compensation", "Boundaries"];
    let mut h = contour();
    let page = op_page::table::page_of(KIND).expect("the Contour page");
    for group in page.groups {
        open_only(&mut h, group.id.section());
        let rows = pane_labels(&h);
        for control in group.controls.iter().filter(|c| !HIDDEN.contains(&c.label)) {
            let drawn = rows.iter().any(|r| r.trim() == control.label) || h.query_all_by_label(control.label).count() > 0;
            assert!(drawn, "{:?} is not in {:?}: {rows:?}", control.label, group.id);
        }
    }
}

#[test]
fn delete_is_in_the_more_menu_and_is_one_undo_step() {
    let mut h = contour();
    assert!(h.query_by_label("Delete operation").is_none(), "no Delete before the menu opens");
    let undo_before = h.state().state.history.done_len();
    more_menu(&mut h);
    h.get_by_label("Delete operation").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert!(model::find_by_name(&st.world, "Contour1").is_none(), "the operation is gone");
    assert_eq!(st.history.done_len(), undo_before + 1, "one undo step");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("undo restores the operation");
    assert!(model::has_toolpath(&st.world, &e), "and its path");
}
