//! The tool library over an operation page that has an edit which is not
//! applied, or a number that is still typed. What leaves the page (a new
//! operation) applies its edits first, and does not run while one is refused.
//! Each other action of the library is a step of its own beside the page: the
//! edit stays on the page, whole, for its own Apply.
//! Gate map: covers ui::state_tool_use, ui::op_draft and
//! ui::egui_app::tool_library_dialog.
//! Provenance: our own tests over our own window; no HSMWorks material
//! involved.

use camcraft_app::operation::{KindInfo, OpParams, OpType};
use egui_kittest::kittest::NodeT;

use super::tool_use::{H, kind, press, select};
use super::*;
use crate::egui_app::op_tabs::SEC_PASSES;
use crate::egui_app::panes::{Cmd, run_cmd};
use crate::egui_app::tool_library_dialog::remove_unused;
use crate::state::{CommandKind, State, ToolUse, UiTarget};

#[path = "tool_use_beside.rs"]
mod beside;

const DRILL: &str = "DR-0600";
const LEAVE: &str = "Stock to leave";

/// What the page of Contour1 has that the document does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edit {
    Good,
    Refused,
    /// In the field only: the caret is still there.
    Typed,
}

const EDITS: [Edit; 3] = [Edit::Good, Edit::Refused, Edit::Typed];

fn st(h: &mut H) -> &mut State {
    &mut h.state_mut().state
}

fn params_of(h: &H, name: &str) -> OpParams {
    let w = &h.state().state.world;
    model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).unwrap_or_else(|| panic!("no {name}")).params
}

fn contour_leave(p: &OpParams) -> f64 {
    let OpParams::Contour { stock_to_leave, .. } = p else { panic!("a contour, not {p:?}") };
    *stock_to_leave
}

/// Type into the field and leave the caret in it.
fn type_in(h: &mut H, label: &str, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, label).click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    h.get_by_role_and_label(Role::SpinButton, label).type_text(text);
    h.run_steps(2);
}

fn depth(p: &OpParams) -> f64 {
    let OpParams::Contour { stepdown, .. } = p else { panic!("a contour, not {p:?}") };
    *stepdown
}

/// The page of Contour1 at its Passes group.
fn page() -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    let s = st(&mut h);
    crate::actions::target(s, UiTarget::Operation("Contour1".into()));
    s.op_groups.show_only(OpType::Contour, SEC_PASSES);
    s.op_tab = SEC_PASSES;
    h.run_steps(4);
    h
}

fn edit(h: &mut H, edit: Edit) {
    match (edit, &mut st(h).op_ui.params) {
        (Edit::Good, OpParams::Contour { stock_to_leave, .. }) => *stock_to_leave = 0.25,
        (Edit::Refused, OpParams::Contour { stepdown, .. }) => *stepdown = 0.0,
        (Edit::Typed, _) => {
            type_in(h, LEAVE, "0.25");
            assert!(!h.state().state.has_page_edits(), "only in the field");
        }
        (_, other) => panic!("a contour, not {other:?}"),
    }
}

/// The page holds its edit, and the document does not have it.
#[track_caller]
fn waits(h: &H, edit: Edit, what: &str) {
    let s = &h.state().state;
    let p = &s.op_ui.params;
    assert_eq!((s.op_ui.name.as_str(), s.pane_target()), ("Contour1", UiTarget::Operation("Contour1".into())), "{what}: {}", s.status);
    if edit == Edit::Refused { assert_eq!(depth(p), 0.0, "{what}") } else { assert_eq!(contour_leave(p), 0.25, "{what}") }
    let stored = params_of(h, "Contour1");
    assert!(depth(&stored) > 0.0 && contour_leave(&stored) == 0.0, "{what}: the document waits for Apply: {}", s.status);
}

fn ops(h: &H) -> Vec<String> {
    camcraft_app::setup::operation_order(&h.state().state.world).into_iter().map(|(n, _)| n).collect()
}

fn done(h: &H) -> usize {
    h.state().state.history.done_len()
}

fn status(h: &H) -> String {
    h.state().state.status.to_string()
}

fn undo(h: &mut H) {
    st(h).pending.push_back(CommandKind::Undo);
    h.run_steps(3);
}

fn new_drill() -> String {
    format!("Use for a new {}", KindInfo::ALL[kind(OpType::Drill)].label)
}

#[test]
fn a_refused_edit_opens_no_library_for_a_new_operation() {
    let mut h = page();
    edit(&mut h, Edit::Refused);
    let before = done(&h);
    run_cmd(Cmd::Create(kind(OpType::Drill)), st(&mut h));
    h.run_steps(5);
    assert!(h.state().state.tool_library.is_none(), "the page stays in front: {}", status(&h));
    waits(&h, Edit::Refused, "the button");
    assert_eq!((ops(&h), done(&h)), (vec!["Contour1".to_owned()], before));
    assert!(status(&h).contains("the edits of Contour1 are not applied"), "{}", status(&h));
}

#[test]
fn a_good_edit_lands_before_the_library_opens_for_a_new_operation() {
    for e in [Edit::Good, Edit::Typed] {
        let mut h = page();
        edit(&mut h, e);
        let before = done(&h);
        run_cmd(Cmd::Create(kind(OpType::Drill)), st(&mut h));
        h.run_steps(6);
        assert_eq!(h.state().state.tool_library.as_ref().and_then(|v| v.target.clone()), Some(ToolUse::New(kind(OpType::Drill))), "{e:?}: {}", status(&h));
        assert_eq!((contour_leave(&params_of(&h, "Contour1")), done(&h)), (0.25, before + 1), "{e:?}: {}", status(&h));
    }
}

/// The edit is made while the library is open for a new operation.
#[test]
fn a_refused_edit_beside_the_library_adds_neither_the_tool_nor_the_operation() {
    let mut h = page();
    st(&mut h).choose_tool_for(ToolUse::New(kind(OpType::Drill)));
    h.run_steps(3);
    edit(&mut h, Edit::Refused);
    let (before, tools) = (done(&h), h.state().state.tool_names());
    select(&mut h, DRILL);
    press(&mut h, &new_drill());
    h.run_steps(3);
    waits(&h, Edit::Refused, "Use for a new operation");
    assert_eq!((ops(&h), h.state().state.tool_names(), done(&h)), (vec!["Contour1".to_owned()], tools, before), "{}", status(&h));
    assert!(status(&h).contains("the edits of Contour1 are not applied"), "{}", status(&h));
    let named = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l.starts_with("Tool library"));
    let window = h.query_all_by_role(Role::Window).find(named).expect("the library stays open");
    assert!(window.query_all_by_label_contains("the edits of Contour1 are not applied").next().is_some(), "the window says it too");
}

#[test]
fn the_edit_of_the_page_is_the_undo_step_before_the_new_operation() {
    for e in [Edit::Good, Edit::Typed] {
        let mut h = page();
        st(&mut h).choose_tool_for(ToolUse::New(kind(OpType::Drill)));
        h.run_steps(3);
        select(&mut h, DRILL);
        if e == Edit::Typed {
            // The window stands over the page: the caret comes by the keyboard.
            h.get_by_role_and_label(Role::SpinButton, LEAVE).focus();
            h.run_steps(2);
            h.input_mut().events.push(Event::Text("0.25".into()));
            h.run_steps(2);
            assert!(h.state().state.op_page.typing, "the caret is in the field");
        } else {
            edit(&mut h, e);
        }
        let before = done(&h);
        h.get_by_role_and_label(Role::Button, &new_drill()).click_accesskit();
        h.run_steps(8);
        assert_eq!(ops(&h).len(), 2, "{e:?}: {}", status(&h));
        assert_eq!((contour_leave(&params_of(&h, "Contour1")), done(&h)), (0.25, before + 2), "{e:?}: {}", status(&h));
        undo(&mut h);
        assert_eq!((ops(&h), h.state().state.tool_names().contains(&DRILL.to_owned())), (vec!["Contour1".to_owned()], false), "{e:?}: the first undo takes the new operation and its tool");
        assert_eq!(contour_leave(&params_of(&h, "Contour1")), 0.25, "{e:?}: and leaves the edit");
        undo(&mut h);
        assert_eq!(contour_leave(&params_of(&h, "Contour1")), 0.0, "{e:?}");
    }
}

/// A page that is not the one of the operation takes no tool for it.
#[test]
fn a_tool_for_an_operation_whose_page_was_left_is_refused() {
    let mut h = page();
    st(&mut h).choose_tool_for(ToolUse::Operation("Contour1".into()));
    h.run_steps(3);
    crate::actions::target(st(&mut h), UiTarget::Stock);
    h.run_steps(3);
    let (n, tools) = (done(&h), h.state().state.tool_names());
    select(&mut h, "EM-0800-4FL");
    press(&mut h, "Use for Contour1");
    h.run_steps(3);
    let w = &h.state().state.world;
    let tool = model::find_by_name(w, "Contour1").and_then(|e| model::operation_of(w, &e)).expect("Contour1").tool;
    assert_eq!((tool.as_str(), done(&h), h.state().state.tool_names()), ("EM-0600-4FL", n, tools), "{}", status(&h));
    assert!(status(&h).contains("the page of Contour1 is not open"), "{}", status(&h));
    assert!(h.query_by_role_and_label(Role::Button, "Use for Contour1").is_some_and(|b| !b.accesskit_node().is_disabled()), "the window stays");
}

/// An undo behind another page: the tool that the operation had is not used
/// any more, whatever its page showed when it was left.
#[test]
fn an_undo_behind_another_page_is_what_unused_reads() {
    let mut h = page();
    st(&mut h).pending.push_back(CommandKind::AddCatalogTool {
        name: "EM-0800-4FL".into(),
        tool: camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").expect("shipped").1,
    });
    h.run_steps(3);
    st(&mut h).put_tool_in_draft("EM-0800-4FL");
    crate::actions::target(st(&mut h), UiTarget::Stock);
    h.run_steps(4);
    assert!(remove_unused::names(&h.state().state).contains(&"EM-0600-4FL".to_owned()), "{}", status(&h));
    undo(&mut h);
    assert_eq!(remove_unused::names(&h.state().state), ["EM-0800-4FL"], "{}", status(&h));
    st(&mut h).pending.push_back(CommandKind::DeleteOperation("Contour1".into()));
    h.run_steps(4);
    assert_eq!(remove_unused::names(&h.state().state), ["EM-0600-4FL", "EM-0800-4FL"], "the operation is gone: {}", status(&h));
}

/// Paste opens the page of the copy: the edits of the page that it leaves go in
/// first, as for a new operation.
#[test]
fn a_paste_leaves_the_page_as_a_new_operation_does() {
    for e in EDITS {
        let mut h = page();
        run_cmd(Cmd::Copy, st(&mut h));
        h.run_steps(3);
        edit(&mut h, e);
        let n = done(&h);
        run_cmd(Cmd::Paste, st(&mut h));
        h.run_steps(8);
        if e == Edit::Refused {
            waits(&h, e, "Paste");
            assert_eq!((ops(&h).len(), done(&h)), (1, n), "{}", status(&h));
            assert!(status(&h).contains("the edits of Contour1 are not applied"), "{}", status(&h));
            continue;
        }
        assert_eq!((ops(&h).len(), done(&h), contour_leave(&params_of(&h, "Contour1"))), (2, n + 2, 0.25), "{e:?}: {}", status(&h));
        undo(&mut h);
        assert_eq!((ops(&h).len(), contour_leave(&params_of(&h, "Contour1"))), (1, 0.25), "{e:?}: the first undo takes the copy only");
    }
}

fn speed(h: &H) -> Option<f64> {
    let w = &h.state().state.world;
    model::find_by_name(w, "Contour1").and_then(|e| model::operation_of(w, &e)).expect("Contour1").spindle_rpm
}

/// A refused spindle speed of -5 on the open page: no tool and no operation, and
/// the reason is said, before the library opens and before "Use for".
#[test]
fn a_refused_spindle_speed_makes_no_tool_and_no_operation() {
    for opened_before in [false, true] {
        let mut h = page();
        if opened_before {
            run_cmd(Cmd::Create(kind(OpType::Drill)), st(&mut h));
            h.run_steps(5);
            assert!(h.state().state.tool_library.is_some(), "a page without edits opens it: {}", status(&h));
        }
        let (n, tools) = (done(&h), h.state().state.tool_names());
        st(&mut h).op_ui.spindle_rpm = Some(-5.0);
        if opened_before {
            select(&mut h, DRILL);
            press(&mut h, &new_drill());
        } else {
            run_cmd(Cmd::Create(kind(OpType::Drill)), st(&mut h));
        }
        h.run_steps(5);
        let s = &h.state().state;
        assert_eq!((ops(&h), s.tool_names(), done(&h)), (vec!["Contour1".to_owned()], tools, n), "{}", s.status);
        assert_eq!((s.op_ui.spindle_rpm, speed(&h), s.tool_library.is_some()), (Some(-5.0), None, opened_before));
        assert!(s.status.contains("operation not added: the edits of Contour1 are not applied"), "{}", s.status);
    }
}

/// A good spindle speed goes in first: the first undo takes the new operation
/// and its tool, the second takes the speed.
#[test]
fn a_good_spindle_speed_is_the_undo_step_before_the_new_operation() {
    let mut h = page();
    run_cmd(Cmd::Create(kind(OpType::Drill)), st(&mut h));
    h.run_steps(5);
    st(&mut h).op_ui.spindle_rpm = Some(4321.0);
    select(&mut h, DRILL);
    press(&mut h, &new_drill());
    h.run_steps(5);
    assert_eq!((ops(&h).len(), speed(&h)), (2, Some(4321.0)), "{}", status(&h));
    undo(&mut h);
    assert_eq!((ops(&h).len(), h.state().state.tool_names().contains(&DRILL.to_owned()), speed(&h)), (1, false, Some(4321.0)), "{}", status(&h));
    undo(&mut h);
    assert_eq!(speed(&h), None, "{}", status(&h));
}
