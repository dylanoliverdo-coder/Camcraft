//! The compact card of the operation pages: one label column, an automatic
//! value in the field's place, and a page that folds what does not fit, but
//! never a group with the focus, an edit or an armed pick.
//! Gate map: covers ui::egui_app::layout (card, auto_row), op_page (plan_b,
//! page_fit, groups) and ui::op_groups.
//! Provenance: our own page law; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::op_tabs::{SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_LEADS, SEC_PASSES};
use super::pane_fold::H;
use super::*;
use camcraft_app::operation::{OpParams, OpType};

fn page(size: Vec2, groups: &[usize]) -> H {
    let mut h = shell_harness();
    h.set_size(size);
    let s = &mut h.state_mut().state;
    crate::actions::target(s, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    let s = &mut h.state_mut().state;
    s.op_groups.fold_all(OpType::Contour, s.op_tab);
    for g in groups {
        s.op_groups.set_open(OpType::Contour, *g, true);
    }
    h.run_steps(4);
    h
}

fn open(h: &H) -> Vec<usize> {
    (0..7).filter(|g| h.state().state.op_groups.is_open(OpType::Contour, *g)).collect()
}

#[path = "page_says_what_cuts.rs"]
mod page_says_what_cuts;

/// A window that holds two groups of a Contour, and one that does not.
const TALL: Vec2 = Vec2::new(1280.0, 2400.0);
const SMALL: Vec2 = Vec2::new(1280.0, 720.0);

#[test]
fn the_fields_of_a_group_start_in_one_column_and_a_typed_feed_reads_as_it_is() {
    let mut h = page(TALL, &[SEC_FEEDS]);
    let left = |h: &H, role, name: &str| h.get_by_role_and_label(role, name).rect().left();
    let (feed, coolant) = (left(&h, Role::SpinButton, "Feed"), left(&h, Role::ComboBox, "Coolant"));
    assert!((feed - coolant).abs() < 1.0, "Feed at {feed}, Coolant at {coolant}");
    // The label column is the narrow one: 100 points, and the gap beside it.
    let label = h.get_by_role_and_label(Role::Label, "Feed").rect().left();
    assert!((100.0..125.0).contains(&(feed - label)), "the label starts at {label}, its field at {feed}");
    let right = |h: &H, role, name: &str| h.get_by_role_and_label(role, name).rect().right();
    let (feed, coolant, tool) = (right(&h, Role::SpinButton, "Feed"), right(&h, Role::ComboBox, "Coolant"), right(&h, Role::ComboBox, "Tool"));
    assert!((feed - coolant).abs() < 2.0 && (feed - tool).abs() < 2.0, "they end at one line: Feed {feed}, Coolant {coolant}, Tool {tool}");
    let s = &mut h.state_mut().state;
    let OpParams::Contour { feed, .. } = &mut s.op_ui.params else { panic!("a contour") };
    *feed = 120.5;
    h.run_steps(2);
    let shown = h.get_by_role_and_label(Role::SpinButton, "Feed").value().unwrap_or_default();
    assert!(shown.starts_with("120.5"), "{shown}");
}

#[test]
fn an_automatic_value_is_taken_by_a_click_and_given_back() {
    let mut h = page(TALL, &[]);
    let s = &mut h.state_mut().state;
    let drill = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").expect("a drill").1;
    s.history.execute(&s.world, camcraft_app::commands::AddTool::new(&s.world, "DR-0600", drill).expect("tool"));
    crate::actions::add_operation_with(s, OpType::Drill.ordinal(), "DR-0600");
    s.drain_actions();
    h.run_steps(2);
    let s = &mut h.state_mut().state;
    if let OpParams::Drill { peck, .. } = &mut s.op_ui.params {
        *peck = 0.0;
    }
    s.op_groups.show_only(OpType::Drill, SEC_PASSES);
    s.op_tab = SEC_PASSES;
    h.run_steps(3);
    let peck = |h: &H| match h.state().state.op_ui.params {
        OpParams::Drill { peck, .. } => peck,
        _ => panic!("a drill"),
    };
    let auto = |h: &H| h.get_by_role_and_label(Role::CheckBox, "Auto").accesskit_node().toggled();
    assert_eq!(auto(&h), Some(egui::accesskit::Toggled::True));
    h.get_by_role_and_label(Role::CheckBox, "Auto").click();
    h.run_steps(3);
    assert!(peck(&h) > 0.0, "the click takes the value");
    assert_eq!(auto(&h), Some(egui::accesskit::Toggled::False));
    h.get_by_role_and_label(Role::CheckBox, "Auto").click();
    h.run_steps(3);
    assert_eq!(peck(&h), 0.0, "and gives it back");
}

#[test]
fn a_group_that_does_not_fit_folds_the_ones_opened_before_it() {
    let h = page(TALL, &[SEC_HEIGHTS, SEC_LEADS, SEC_PASSES]);
    assert_eq!(open(&h), [SEC_HEIGHTS, SEC_PASSES, SEC_LEADS], "they fit");
    let h = page(SMALL, &[SEC_GEO, SEC_HEIGHTS, SEC_LEADS, SEC_PASSES]);
    assert_eq!(open(&h), [SEC_GEO, SEC_PASSES], "the last one stays, and Geometry");
}

#[test]
fn a_group_with_an_edit_an_armed_pick_or_the_focus_does_not_fold() {
    let mut h = page(SMALL, &[SEC_LEADS]);
    crate::start_exit_pick::arm(&mut h.state_mut().state, crate::start_exit_pick::StartExitRole::Start);
    h.run_steps(2);
    h.state_mut().state.op_groups.set_open(OpType::Contour, SEC_PASSES, true);
    h.run_steps(4);
    assert_eq!(open(&h), [SEC_PASSES, SEC_LEADS], "the button of the armed pick stays");
    assert!(crate::start_exit_pick::collecting(&h.state().state));

    // The group with the focus stays too.
    let mut h = page(SMALL, &[SEC_FEEDS]);
    h.get_by_role_and_label(Role::SpinButton, "Feed").focus();
    h.run_steps(2);
    h.state_mut().state.op_groups.set_open(OpType::Contour, SEC_LEADS, true);
    h.state_mut().state.op_groups.set_open(OpType::Contour, SEC_PASSES, true);
    h.run_steps(4);
    assert_eq!(open(&h), [SEC_PASSES, SEC_FEEDS], "the leads fold, the group with the focus stays");

    let mut h = page(SMALL, &[SEC_HEIGHTS]);
    let s = &mut h.state_mut().state;
    if let OpParams::Contour { feed, .. } = &mut s.op_ui.params {
        *feed += 1.0;
    }
    s.op_groups.set_open(OpType::Contour, SEC_LEADS, true);
    s.op_groups.set_open(OpType::Contour, SEC_PASSES, true);
    h.run_steps(4);
    assert_eq!(open(&h), [SEC_HEIGHTS, SEC_PASSES, SEC_LEADS], "an edit that is not applied stays in sight");
}
