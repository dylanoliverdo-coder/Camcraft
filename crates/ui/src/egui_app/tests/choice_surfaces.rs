//! #6302 slice G5: the Stock page's shape choice (a kit choice since the
//! radio buttons left) in the real shell: a pick writes its value, a click
//! on the option already chosen changes nothing and marks nothing, and a
//! value that matches no option shows none as chosen and stays as it is.
//! Gate map: covers ui::egui_app::stock_page, ui::egui_app::layout::segments.
//! Provenance: our own page law over the real shell.

use super::*;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::NodeT;

type H = Harness<'static, ShellUi>;

fn stock_page() -> H {
    let mut h = shell_harness();
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(3);
    h
}

fn on(h: &H, label: &str) -> bool {
    h.get_by_role_and_label(Role::Button, label).accesskit_node().toggled() == Some(Toggled::True)
}

#[test]
fn the_stock_shape_choice_writes_the_pick_and_ignores_the_chosen_one() {
    let mut h = stock_page();
    assert!(on(&h, "Box") && !on(&h, "Cylinder"), "the box is chosen at first");
    h.get_by_role_and_label(Role::Button, "Cylinder").click();
    h.run_steps(3);
    assert_eq!(h.state().state.stock_ui.shape, 1);
    assert!(on(&h, "Cylinder") && !on(&h, "Box"));
    let doc = h.state().state.doc_version;
    h.get_by_role_and_label(Role::Button, "Cylinder").click();
    h.run_steps(3);
    assert_eq!(h.state().state.stock_ui.shape, 1, "the same pick changes nothing");
    assert_eq!(h.state().state.doc_version, doc, "and marks nothing");
    assert!(h.state().state.pending.is_empty(), "the pick is a draft: it queues no command");
}

#[test]
fn a_stock_shape_that_matches_no_option_shows_none_chosen_and_is_kept() {
    let mut h = stock_page();
    h.state_mut().state.stock_ui.shape = 9;
    h.run_steps(4);
    for label in ["Box", "Cylinder", "From model"] {
        assert!(!on(&h, label), "{label} is not chosen for an unknown shape");
    }
    assert_eq!(h.state().state.stock_ui.shape, 9, "a draw never writes the first option");
}

/// D38 (owner, 21 Dec): the Stock group has no unit control; the unit is a
/// preference of new projects (Settings), and a project keeps its own.
#[test]
fn the_stock_page_has_no_unit_control() {
    let h = stock_page();
    assert!(h.query_by_label("Units").is_none(), "no Units row on the stock page");
    assert!(h.query_by_label("Millimeters").is_none() && h.query_by_label("Inches").is_none());
}
