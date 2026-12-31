//! The edit rule of the operation page in the window (flow slice 19): the
//! footer, the keys, and an agent. The rule without a window is in
//! `op_draft_tests`.
//! Gate map: covers ui::egui_app::op_page (actions, keys, menu),
//! ui::egui_app::panes (shortcuts), ui::mcp_host and ui::op_draft.
//! Provenance: our own tests; no vendor material.

use std::path::PathBuf;

use camcraft_app::mcp::{Inbox, Request};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use serde_json::{Value, json};

use super::*;
use crate::egui_app::op_page;
use crate::egui_app::op_tabs::SEC_PASSES;

#[path = "page_look.rs"]
mod page_look;
#[path = "page_reads.rs"]
mod page_reads;
#[path = "typed_leaves.rs"]
mod typed_leaves;
#[path = "typed_doors.rs"]
mod typed_doors;
#[path = "typed_walk.rs"]
mod typed_walk;

type H = Harness<'static, ShellUi>;

const OP: &str = "Contour1";
const FIELD: &str = "Stock to leave";

/// The seed's Contour on its page, with the Passes group open.
fn passes() -> H {
    let mut h = shell_harness();
    let st = &mut h.state_mut().state;
    crate::actions::target(st, UiTarget::Operation(OP.into()));
    st.op_groups.show_only(camcraft_app::operation::OpType::Contour, SEC_PASSES);
    st.op_tab = SEC_PASSES;
    h.run_steps(3);
    h
}

/// Type into the field, and leave the caret in it.
fn type_only(h: &mut H, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, FIELD).click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
    h.get_by_role_and_label(Role::SpinButton, FIELD).type_text(text);
    h.run_steps(2);
}

fn type_and_enter(h: &mut H, text: &str) {
    type_only(h, text);
    h.key_press(Key::Enter);
    h.run_steps(2);
}

fn leave_of(params: &OpParams) -> f64 {
    match params {
        OpParams::Contour { stock_to_leave, .. } => *stock_to_leave,
        other => panic!("a contour, not {other:?}"),
    }
}

fn draft(h: &H) -> f64 {
    leave_of(&h.state().state.op_ui.params)
}

fn stored(h: &H) -> f64 {
    let w = &h.state().state.world;
    leave_of(&model::find_by_name(w, OP).and_then(|e| model::operation_of(w, &e)).expect("the operation").params)
}

fn in_file(path: &std::path::Path) -> f64 {
    let world = camcraft_app::world::new_world();
    camcraft_app::project::load(&world, path).unwrap_or_else(|e| panic!("load: {e}"));
    let params = model::find_by_name(&world, OP).and_then(|e| model::operation_of(&world, &e)).expect("the operation").params;
    leave_of(&params)
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("camcraft-op-page-{}-{name}.camproj", std::process::id()))
}

fn esc(h: &mut H) {
    h.key_press(Key::Escape);
    h.run_steps(2);
}

fn says(h: &H, line: &str) -> bool {
    h.query_by_label(line).is_some()
}

/// Close, Apply, Generate from the left, the primary one at the right edge;
/// Apply is dark until there is an edit, and the line says it.
#[test]
fn the_footer_has_the_kit_order_and_says_what_is_not_applied() {
    let mut h = passes();
    // The footer's buttons: the ones on the Properties card.
    let pane = h.get_by_role_and_label(Role::Pane, "Properties").rect();
    let at = |h: &H, label: &str| {
        h.query_all_by_role_and_label(Role::Button, label).map(|n| n.rect()).find(|r| pane.contains_rect(*r)).unwrap_or_else(|| panic!("{label}"))
    };
    let (close, apply, generate) = (at(&h, "Close"), at(&h, "Apply"), at(&h, "Generate"));
    assert!(close.right() <= apply.left() && apply.right() <= generate.left(), "{close:?} {apply:?} {generate:?}");
    assert!(pane.right() - generate.right() < 24.0, "the primary button is at the right edge: {generate:?} in {pane:?}");
    assert!(h.get_by_role_and_label(Role::Button, "Apply").accesskit_node().is_disabled());
    // The walk of 22 Dec: a page with nothing pending says nothing.
    assert!(!says(&h, "Esc closes this page"));
    type_and_enter(&mut h, "0.7");
    esc(&mut h); // the field gives the keys back
    assert!(!h.get_by_role_and_label(Role::Button, "Apply").accesskit_node().is_disabled());
    assert!(says(&h, "1 edit not applied \u{b7} Esc discards it"));
    // D34: the line stands beside the buttons, on their row.
    let line = h.get_by_label("1 edit not applied \u{b7} Esc discards it").rect();
    assert!(line.right() <= close.left() + 1.0 && close.y_range().contains(line.center().y), "{line:?} beside {close:?}");
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
    assert_eq!(stored(&h), 0.7);
    assert!(!says(&h, "Esc closes this page"), "nothing pending: no line");
}

/// D34 with the real key: the field, the edits, the page. Undo brings a
/// discard back.
#[test]
fn esc_takes_the_field_then_the_edits_then_the_page() {
    let mut h = passes();
    let before = stored(&h);
    type_and_enter(&mut h, "0.7");
    type_only(&mut h, "0.9");
    assert!(says(&h, "1 edit not applied \u{b7} Esc takes back this field"), "{}", h.state().state.esc_line());
    esc(&mut h);
    assert_eq!(draft(&h), 0.7, "only the field went back");
    assert!(says(&h, "1 edit not applied \u{b7} Esc discards it"));
    esc(&mut h);
    assert_eq!((draft(&h), stored(&h)), (before, before));
    assert_eq!(h.state().state.pane_target(), UiTarget::Operation(OP.into()), "it stays on the page");
    assert!(!says(&h, "Esc closes this page"), "nothing pending: no line");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(draft(&h), 0.7, "{}", *h.state().state.status);
    esc(&mut h);
    esc(&mut h);
    assert_eq!(h.state().state.pane_target(), UiTarget::None);
    assert_eq!(stored(&h), before, "a discarded edit is not applied by the close");
}

/// "Discard edits" of the page's menu is the same as Esc.
#[test]
fn the_menu_discards_the_edits() {
    let mut h = passes();
    let before = stored(&h);
    type_and_enter(&mut h, "0.7");
    esc(&mut h);
    h.get_by_label(op_page::MENU_NAME).click();
    h.run_steps(2);
    h.get_by_label("Discard edits").click();
    h.run_steps(3);
    assert_eq!((draft(&h), stored(&h)), (before, before));
    assert!(h.state().state.can_undo_discard());
}

/// Ctrl+S with the caret in the field: the file has the number on the screen.
#[test]
fn save_ends_the_field_that_is_typed_in() {
    let mut h = passes();
    let path = temp("save");
    h.state_mut().state.project_path = Some(path.clone());
    type_only(&mut h, "0.7");
    assert_eq!(draft(&h), stored(&h), "the number is only in the field");
    h.key_press_modifiers(Modifiers::COMMAND, Key::S);
    h.run_steps(4);
    assert!(path.exists(), "{}", *h.state().state.status);
    assert_eq!((in_file(&path), stored(&h)), (0.7, 0.7));
    let _ = std::fs::remove_file(path);
}

/// Ctrl+G too: the path is of the number on the screen.
#[test]
fn generate_ends_the_field_that_is_typed_in() {
    let mut h = passes();
    type_only(&mut h, "0.7");
    h.key_press_modifiers(Modifiers::COMMAND, Key::G);
    h.run_steps(4);
    assert_eq!(stored(&h), 0.7, "{}", *h.state().state.status);
}

fn ask(h: &mut H, name: &str, args: Value) -> std::sync::mpsc::Receiver<Option<String>> {
    let (tx, inbox) = Inbox::channel();
    h.state_mut().state.mcp = Some(inbox);
    let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
    let (request, answer) = Request::pair(line);
    tx.send(request).expect("inbox open");
    answer
}

fn reply(answer: &std::sync::mpsc::Receiver<Option<String>>) -> Value {
    let line = answer.try_recv().expect("the frame answered").expect("a reply line");
    serde_json::from_str(&line).expect("json")
}

/// An agent that checks the user's program checks what the user sees, also
/// the number that is still in its field.
#[test]
fn an_agent_gets_the_number_that_the_page_shows() {
    let mut h = passes();
    type_only(&mut h, "0.7");
    let answer = ask(&mut h, "verify", json!({}));
    h.run_steps(4);
    let said = reply(&answer);
    assert_eq!(said["result"]["isError"], json!(false), "{said}");
    assert_eq!(stored(&h), 0.7, "the field ended, and the edit went first");
}

/// Edits that the document refuses refuse the agent's call too, by name, and
/// an agent's own change leaves the user's edits on the page.
#[test]
fn an_agent_neither_skips_nor_drops_the_edits() {
    let mut h = passes();
    let path = temp("refused");
    if let OpParams::Contour { stock_to_leave, stepdown, .. } = &mut h.state_mut().state.op_ui.params {
        *stock_to_leave = 0.7;
        *stepdown = -1.0;
    }
    let answer = ask(&mut h, "verify", json!({}));
    h.run_steps(3);
    let said = reply(&answer);
    assert_eq!(said["result"]["isError"], json!(true), "{said}");
    assert!(said.to_string().contains("the edits of Contour1 are not applied"), "{said}");
    assert!(!path.exists());

    let answer = ask(&mut h, "edit_operation", json!({ "name": OP, "params": { "feed": 777.0 } }));
    h.run_steps(3);
    assert_eq!(reply(&answer)["result"]["isError"], json!(false));
    let OpParams::Contour { stock_to_leave, stepdown, feed, .. } = &h.state().state.op_ui.params else { panic!("a contour") };
    assert_eq!((*stock_to_leave, *stepdown, *feed), (0.7, -1.0, 777.0), "mine stay, the agent's feed comes in");
}

/// The walk of 22 Dec: the picks sit in the Geometry group with no header of
/// their own, so a fresh page opens one group, not Geometry and Selection;
/// the footer and the picking line are in shop words.
#[test]
fn the_geometry_group_holds_the_picks_with_no_second_header() {
    let mut h = shell_harness();
    let st = &mut h.state_mut().state;
    crate::actions::target(st, UiTarget::Operation(OP.into()));
    st.op_groups.show_only(camcraft_app::operation::OpType::Contour, crate::egui_app::op_tabs::SEC_GEO);
    st.op_tab = crate::egui_app::op_tabs::SEC_GEO;
    h.run_steps(3);
    let texts: Vec<String> = super::structural::painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().any(|t| t == "Click selects:"), "the picks are on the page: {texts:?}");
    assert!(!texts.iter().any(|t| t == "SELECTION"), "no second group header: {texts:?}");
    assert!(!says(&h, "Esc closes this page"), "nothing pending: no line");
}

/// A window of the key-owner list (#8476) is open over the page: Esc is the
/// window's, and the edits of the page behind it stay.
#[test]
fn esc_with_a_holder_window_open_does_not_drop_the_edits_behind_it() {
    let (mut lost, mut opened) = (Vec::new(), 0);
    for (title, open) in crate::egui_app::suites::key_owner_tests::OPENERS.iter() {
        let mut h = passes();
        type_and_enter(&mut h, "0.7");
        esc(&mut h); // the field gives the keys back
        assert_eq!(draft(&h), 0.7, "{title}: the edit is on the page");
        open(&mut h.state_mut().state);
        h.run_steps(3);
        // A window that took the pane to another page, or that closed itself
        // for the tool that this document lacks, is no window over this one.
        if draft(&h) != 0.7
            || h.state().state.pane_target() != UiTarget::Operation(OP.into())
            || crate::egui_app::panes::window_on_top(&h.state().state).is_none()
        {
            continue;
        }
        esc(&mut h);
        if draft(&h) != 0.7 {
            let st = &h.state().state;
            lost.push(format!("{title}: draft {}, stored {}, page {:?}, status {:?}", draft(&h), stored(&h), st.pane_target(), *st.status));
        }
        opened += 1;
    }
    assert!(lost.is_empty(), "Esc over these windows dropped the edit of the page: {lost:?}");
    assert!(opened >= 10, "only {opened} windows were tried over the page");
}

/// Drawing a row writes nothing. A tab count of 100 is
/// clamped by its row, and Save or Close with no touch of a control must not
/// commit the 99.
#[test]
fn opening_passes_changes_no_number_of_the_document() {
    let mut h = shell_harness();
    {
        let st = &mut h.state_mut().state;
        let mut params = model::find_by_name(&st.world, OP).and_then(|e| model::operation_of(&st.world, &e)).expect("op").params;
        let OpParams::Contour { tab_count, .. } = &mut params else { panic!("a contour") };
        *tab_count = 100;
        st.pending.push_back(CommandKind::EditOperationParams { name: OP.into(), params });
        st.drain_actions();
        crate::actions::target(st, UiTarget::Operation(OP.into()));
        st.op_groups.show_only(camcraft_app::operation::OpType::Contour, SEC_PASSES);
        st.op_tab = SEC_PASSES;
    }
    h.run_steps(5);
    let count = |h: &H| {
        let w = &h.state().state.world;
        match model::find_by_name(w, OP).and_then(|e| model::operation_of(w, &e)).expect("op").params {
            OpParams::Contour { tab_count, .. } => tab_count,
            other => panic!("a contour, not {other:?}"),
        }
    };
    assert!(!h.state().state.has_page_edits(), "a look is no edit");
    let path = temp("look.camproj");
    h.state_mut().state.pending.push_back(CommandKind::SaveProjectFile(path.clone()));
    h.run_steps(4);
    assert_eq!(count(&h), 100, "Save did not change the tab count");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_action_bar_carries_the_four_verbs() {
    use crate::egui_app::dialog_tests::{opened, page, pocket};
    use egui_kittest::kittest::Queryable;
    let mut harness = page(opened(pocket(camcraft_app::machining3d::Entry3D::Plunge)));
    harness.run();
    // Flow slice 19: Close, Apply and Generate in the footer; Clear toolpath
    // and Delete operation in the page's menu.
    for verb in ["Close", "Apply", "Generate"] {
        assert!(harness.query_by_label(verb).is_some(), "the bar shows {verb}");
    }
    harness.get_by_label(op_page::MENU_NAME).click();
    harness.run();
    for verb in ["Clear toolpath", "Discard edits", "Delete operation"] {
        assert!(harness.query_by_label(verb).is_some(), "the menu shows {verb}");
    }
    assert!(harness.query_by_label("Apply Parameters").is_none(), "the old footer is gone");
    // Nothing generated and nothing edited: the reasons are hovers, not lines.
    assert!(harness.query_by_label_contains("no parameter differs").is_none(), "no extra sentence");
    harness.get_by_label("Delete operation").click();
    harness.run();
    assert!(
        matches!(harness.state().pending.back().map(|c| c.act()), Some(crate::state::CommandKind::DeleteOperation(n)) if n == "Op"),
        "Delete rides its command"
    );
}
