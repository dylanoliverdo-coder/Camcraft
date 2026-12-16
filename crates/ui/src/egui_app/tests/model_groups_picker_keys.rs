//! The model group picker on the kit menu: the arms that the first tests
//! do not reach - New group, untick, Cancel of the chooser, Escape, a press
//! outside, a lost window focus (#6302).
//!
//! Provenance: CamCraft's own UI tests over the app's group commands.

use camcraft_app::model_group;
use egui::{Event, Modifiers, Pos2};

use super::super::*;
use crate::state::{CommandKind, ModelGroupAction, ModelGroupPicker};

/// A shell with one empty group "Assembly" (key `ModelGroup1`).
fn grouped_shell() -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::ModelGroup(ModelGroupAction::Create {
        label: Some("Assembly".into()),
        members: Vec::new(),
    }));
    h.run_steps(3);
    h
}

fn open(h: &Harness<'static, ShellUi>) -> bool {
    h.state().state.model_groups.model_group_picker.is_some()
}

fn press_at(h: &mut Harness<'static, ShellUi>, pos: Pos2) {
    h.input_mut().events.push(Event::PointerMoved(pos));
    h.run();
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
        h.run();
    }
    h.run_steps(2);
}

#[test]
fn new_model_group_row_creates_a_group_with_the_model_and_closes() {
    let mut h = grouped_shell();
    h.state_mut().state.open_model_group_choice("Block", 0);
    h.run_steps(3);
    h.get_by_label("New model group…").click();
    h.run_steps(4);
    assert!(!open(&h));
    assert_eq!(model_group::group_members(&h.state().state.world, "ModelGroup2"), Some(vec!["Block".into()]));
}

#[test]
fn choose_group_cancel_closes_and_writes_nothing() {
    let mut h = grouped_shell();
    h.state_mut().state.open_model_group_choice("Block", 0);
    h.run_steps(3);
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert!(!open(&h));
    assert_eq!(model_group::group_members(&h.state().state.world, "ModelGroup1"), Some(Vec::new()));
    assert!(model_group::group_members(&h.state().state.world, "ModelGroup2").is_none());
}

#[test]
fn a_ticked_member_unticks_on_the_second_click() {
    let mut h = grouped_shell();
    h.get_by_label("Add models…").click();
    h.run_steps(3);
    let block = |h: &Harness<'static, ShellUi>| h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Block").click();
    block(&h);
    h.run_steps(2);
    block(&h);
    h.run_steps(2);
    assert!(matches!(
        &h.state().state.model_groups.model_group_picker,
        Some(ModelGroupPicker::Members { members, .. }) if members.is_empty()
    ));
}

#[test]
fn a_press_outside_closes_a_browser_row_chooser_but_not_the_page_checklist() {
    let mut h = grouped_shell();
    h.state_mut().state.open_model_group_choice("Block", 0);
    h.run_steps(3);
    press_at(&mut h, Pos2::new(700.0, 400.0));
    assert!(!open(&h), "the chooser on a Browser row closes");
    h.state_mut().state.open_model_group_members("ModelGroup1", None, Some([420.0, 160.0]));
    h.run_steps(3);
    press_at(&mut h, Pos2::new(700.0, 400.0));
    assert!(open(&h), "the page checklist stays open");
}

#[test]
fn a_lost_window_focus_closes_nothing() {
    let mut h = grouped_shell();
    h.state_mut().state.open_model_group_choice("Block", 0);
    h.run_steps(3);
    h.input_mut().events.push(Event::WindowFocused(false));
    h.run_steps(3);
    assert!(open(&h));
}

/// Escape is Cancel: it closes the chooser and the checklist and writes
/// nothing (docs/ui/structure.md section 2).
#[test]
fn escape_cancels_the_chooser_and_the_checklist() {
    let mut h = grouped_shell();
    h.state_mut().state.open_model_group_choice("Block", 0);
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!open(&h), "Escape closes the chooser");
    h.state_mut().state.open_model_group_members("ModelGroup1", None, Some([420.0, 160.0]));
    h.run_steps(3);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Block").click();
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!open(&h), "Escape closes the checklist");
    assert_eq!(model_group::group_members(&h.state().state.world, "ModelGroup1"), Some(Vec::new()));
}

/// With the picker closed, a kit menu still gets Escape: the picker takes
/// the key only while it is open.
#[test]
fn with_the_picker_closed_the_display_menu_still_gets_escape() {
    let mut h = grouped_shell();
    assert!(!open(&h));
    h.state_mut().state.display_menu_open = true;
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!h.state().state.display_menu_open);
}

/// A member row keeps the kit menu open after a pick (so the checklist is
/// edited before one Apply); the chooser's rows close it.
#[test]
fn member_rows_keep_the_menu_open_and_choice_rows_do_not() {
    let mut h = grouped_shell();
    h.state_mut().state.open_model_group_members("ModelGroup1", None, Some([420.0, 160.0]));
    let draft = h.state().state.model_groups.model_group_picker.clone().expect("open");
    let rows = crate::egui_app::model_group_menu::picker_items(&h.state().state, &draft);
    let members: Vec<_> = rows.iter().filter(|r| r.id.starts_with("model-group-member:")).collect();
    assert!(!members.is_empty() && members.iter().all(|r| r.keep_open));
    assert!(rows.iter().filter(|r| !r.id.starts_with("model-group-member:")).all(|r| !r.keep_open));
}
