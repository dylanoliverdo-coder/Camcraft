//! A number that is typed on the operation page and not committed, and a door
//! that is not pressed with the mouse: the number is in the page's draft before
//! the door runs. No door is on a list for this; `typed_walk` presses each
//! control that the window offers.
//! Gate map: covers ui::egui_app::fields_typed_first, ui::egui_app::op_page,
//! ui::egui_app::issues_card, ui::egui_app::browser_pane,
//! ui::egui_app::fields_numeric and ui::state_follow (run_queue).
//! Provenance: our own tests; no vendor material.

use egui::accesskit::Role;

use super::typed_leaves::{CONTOURS, POCKETS, open, page, pair_page, params_of, pocket_stepover, stored, type_in};
use super::*;

#[path = "typed_over_editor.rs"]
mod over_editor;

type H = Harness<'static, ShellUi>;

/// Press the button `label` of the Properties card as a screen reader does.
fn footer(h: &H, label: &str) {
    let pane = h.get_by_role_and_label(Role::Pane, "Properties").rect();
    h.query_all_by_role_and_label(Role::Button, label)
        .find(|n| pane.contains_rect(n.rect()))
        .unwrap_or_else(|| panic!("no {label} on the page"))
        .click_accesskit();
}

fn status(h: &H) -> String {
    h.state().state.status.to_string()
}

fn steps(h: &H) -> usize {
    h.state().state.history.done_len()
}

/// The pocket page with 0.7 typed over 2.0, the caret still in the field.
fn typed() -> H {
    let mut h = pair_page(&POCKETS);
    type_in(&mut h, "Stepover", "0.7");
    assert_eq!(stored(&h, &POCKETS, "P1"), 2.0, "the number is only in the field");
    assert!(!h.state().state.has_page_edits(), "and not in the draft");
    h
}

/// Close applies what is typed, and closes.
#[test]
fn close_applies_the_typed_number() {
    let mut h = typed();
    footer(&h, "Close");
    h.run_steps(8);
    assert_eq!(stored(&h, &POCKETS, "P1"), 0.7, "{}", status(&h));
    assert_eq!(page(&h), UiTarget::None, "the page is closed");
}

/// Apply applies what is typed.
#[test]
fn apply_applies_the_typed_number() {
    let mut h = typed();
    footer(&h, "Apply");
    h.run_steps(8);
    assert_eq!(stored(&h, &POCKETS, "P1"), 0.7, "{}", status(&h));
}

/// Generate with an edit in the draft and a number in the field: one undo step
/// has the two.
#[test]
fn generate_lands_the_draft_and_the_typed_number_as_one_step() {
    let mut h = pair_page(&POCKETS);
    h.state_mut().state.op_ui.spindle_rpm = Some(4321.0);
    type_in(&mut h, "Stepover", "0.7");
    let before = steps(&h);
    footer(&h, "Generate");
    h.run_steps(4);
    let edits: Vec<usize> = vec![steps(&h) - before];
    h.run_steps(12);
    assert_eq!(stored(&h, &POCKETS, "P1"), 0.7, "{}", status(&h));
    h.state_mut().state.settle();
    let after = steps(&h);
    // Undo until the stepover is back: the speed goes with it.
    while stored(&h, &POCKETS, "P1") == 0.7 {
        h.state_mut().state.run(CommandKind::Undo);
    }
    let w = &h.state().state.world;
    let op = model::find_by_name(w, "P1").and_then(|e| model::operation_of(w, &e)).expect("P1");
    assert_ne!(op.spindle_rpm, Some(4321.0), "the two edits are one step ({edits:?} steps early, {after} at the end, {before} before)");
}

/// Regenerate in the Issues card.
#[test]
fn regenerate_in_issues_takes_the_typed_number() {
    let mut h = pair_page(&CONTOURS);
    h.state_mut().state.run(CommandKind::EditOperationSpindleRpm { name: "Contour1".into(), spindle_rpm: Some(4000.0), note: None });
    let mut params = params_of(&h, "Contour1");
    if let OpParams::Contour { stock_to_leave, .. } = &mut params {
        *stock_to_leave = 0.1;
    }
    h.state_mut().state.run(CommandKind::EditOperationParams { name: "Contour1".into(), params });
    h.state_mut().dock.unfold(&Tab::Issues);
    h.run_steps(4);
    // An edit of the draft too: the two land in one step.
    h.state_mut().state.op_ui.spindle_rpm = Some(4321.0);
    type_in(&mut h, "Stock to leave", "0.7");
    let button = h.query_all_by_role_and_label(Role::Button, "Regenerate").next().expect("a stale row with Regenerate");
    button.click_accesskit();
    h.run_steps(12);
    assert_eq!(stored(&h, &CONTOURS, "Contour1"), 0.7, "{}", status(&h));
    h.state_mut().state.settle();
    while stored(&h, &CONTOURS, "Contour1") == 0.7 {
        h.state_mut().state.run(CommandKind::Undo);
    }
    let w = &h.state().state.world;
    let op = model::find_by_name(w, "Contour1").and_then(|e| model::operation_of(w, &e)).expect("Contour1");
    assert_eq!(op.spindle_rpm, Some(4000.0), "one step for the two edits");
}

/// Copy in the row menu of the Browser: the copy has the number of the page.
#[test]
fn copy_in_the_row_menu_takes_the_typed_number() {
    let mut h = typed();
    h.get_by_label("Browser: P1").click_secondary();
    h.run_steps(3);
    h.get_by_label("More").click_accesskit();
    h.run_steps(3);
    h.get_by_label("Copy operation").click_accesskit();
    h.run_steps(6);
    let copy = h.state().state.operation_clipboard.as_ref().unwrap_or_else(|| panic!("no copy: {}", status(&h)));
    assert_eq!(pocket_stepover(&copy.operation.params), 0.7);
}

/// Two setups; the page of P1 is open, and the first setup is the active one.
fn two_setups() -> H {
    let mut h = pair_page(&POCKETS);
    for _ in 0..2 {
        h.state_mut().state.run(CommandKind::CreateSetup { name: None, datum_from: None });
        h.run_steps(2);
    }
    h.state_mut().state.run(CommandKind::ActivateSetup(Some("Setup1".into())));
    open(&mut h, &POCKETS, "P1");
    type_in(&mut h, "Stepover", "0.7");
    assert_eq!(active(&h).as_deref(), Some("Setup1"));
    h
}

fn active(h: &H) -> Option<String> {
    camcraft_app::setup::active(&h.state().state.world)
}

fn labels(h: &H) -> Vec<String> {
    use egui_kittest::kittest::NodeT;
    h.root().children_recursive().filter_map(|n| n.accesskit_node().label()).collect()
}

/// The stock row of the last setup.
fn stock_of_setup2(h: &H) {
    let Some(row) = h.query_all_by_label("Browser: Stock").last() else { panic!("no stock row: {:?}", labels(h)) };
    row.click_accesskit();
}

/// A row of another setup: the number lands in its own operation, and then
/// the setup changes.
#[test]
fn a_row_of_another_setup_waits_for_the_typed_number() {
    let mut h = two_setups();
    stock_of_setup2(&h);
    h.run_steps(10);
    assert_eq!(stored(&h, &POCKETS, "P1"), 0.7, "{}", status(&h));
    assert_eq!(active(&h).as_deref(), Some("Setup2"), "{}", status(&h));
    assert_eq!(page(&h), UiTarget::Stock);
}

/// "Choose offset" of an Issues row of another setup.
#[test]
fn choose_offset_in_issues_waits_for_the_typed_number() {
    let mut h = two_setups();
    h.state_mut().dock.unfold(&Tab::Issues);
    h.run_steps(3);
    let Some(button) = h.query_all_by_role_and_label(Role::Button, "Choose offset").next() else { panic!("no row: {:?}", labels(&h)) };
    button.click_accesskit();
    h.run_steps(10);
    assert_eq!(stored(&h, &POCKETS, "P1"), 0.7, "{}", status(&h));
    assert_eq!(active(&h).as_deref(), Some("Setup2"), "{}", status(&h));
}

/// "abc" on one page is not the news of the next one.
#[test]
fn a_refused_text_is_not_said_of_another_operation_or_document() {
    let mut h = pair_page(&POCKETS);
    type_in(&mut h, "Stepover", "abc");
    h.get_by_label("Browser: P2").click_accesskit();
    h.run_steps(8);
    assert!(status(&h).contains("Stepover: not applied"), "the leave itself says it: {}", status(&h));
    type_in(&mut h, "Stepover", "4.0");
    h.get_by_label("Browser: P1").click_accesskit();
    h.run_steps(8);
    assert_eq!(stored(&h, &POCKETS, "P2"), 4.0);
    assert!(!status(&h).contains("is no number"), "{}", status(&h));
    // A new document, and its save.
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(6);
    let path = std::env::temp_dir().join(format!("camcraft-doors-{}.camproj", std::process::id()));
    h.state_mut().state.pending.push_back(CommandKind::SaveProjectFile(path.clone()));
    h.run_steps(4);
    let _ = std::fs::remove_file(path);
    assert!(status(&h).contains("saved") && !status(&h).contains("is no number"), "{}", status(&h));
}

/// The speed of the operation gives its number at the end of the typing too.
#[test]
fn close_applies_the_typed_speed() {
    let mut h = pair_page(&POCKETS);
    let kind = camcraft_app::operation::OpType::Pocket;
    let feeds = crate::egui_app::op_tabs::SEC_FEEDS;
    let st = &mut h.state_mut().state;
    st.op_groups.show_only(kind, feeds);
    st.op_tab = feeds;
    h.run_steps(3);
    let field = "Operation spindle speed";
    h.get_by_label(field).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(field).click();
    h.run_steps(2);
    h.get_by_label(field).type_text("4321");
    h.run_steps(2);
    assert!(h.state().state.op_page.typing, "the caret is in the field");
    footer(&h, "Close");
    h.run_steps(1);
    assert_eq!(h.state().state.op_ui.spindle_rpm, Some(4321.0), "it is in the draft before Close runs: {}", status(&h));
    h.run_steps(8);
    let w = &h.state().state.world;
    let op = model::find_by_name(w, "P1").and_then(|e| model::operation_of(w, &e)).expect("P1");
    assert_eq!(op.spindle_rpm, Some(4321.0), "{}", status(&h));
}

/// The document refuses the edits of the page: the page stays with the reason,
/// and the other setup is not activated.
#[test]
fn a_refused_edit_keeps_the_page_and_the_setup() {
    let mut h = two_setups();
    if let OpParams::Pocket { bottom_z, .. } = &mut h.state_mut().state.op_ui.params {
        bottom_z.offset = 30.0; // over the top: no cut
    }
    stock_of_setup2(&h);
    h.run_steps(10);
    assert_eq!(page(&h), UiTarget::Operation("P1".into()), "{}", status(&h));
    assert!(status(&h).contains("not applied"), "{}", status(&h));
    assert_eq!(active(&h).as_deref(), Some("Setup1"));
    assert_eq!(pocket_stepover(&h.state().state.op_ui.params), 0.7, "the number is on the page");
}

/// A command from outside that no list names: another setup becomes active
/// while a number is typed. The page and its field stay the same, and the number
/// is in the draft.
#[test]
fn a_setup_activated_from_outside_leaves_the_number_on_its_page() {
    let mut h = two_setups();
    h.state_mut().state.pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into())));
    h.run_steps(6);
    assert_eq!(active(&h).as_deref(), Some("Setup2"));
    assert_eq!(page(&h), UiTarget::Operation("P1".into()));
    assert_eq!(pocket_stepover(&h.state().state.op_ui.params), 0.7, "{}", status(&h));
}

/// The setup changes with no command of the queue (an undo in the core, a
/// script): the field of the operation is the same field, with its text.
#[test]
fn the_field_of_an_operation_does_not_change_with_the_active_setup() {
    let mut h = two_setups();
    let st = &mut h.state_mut().state;
    let other = camcraft_app::commands::ActivateSetup::new(&st.world, Some("Setup2")).expect("activate");
    st.history.execute(&st.world, other);
    st.doc_version += 1;
    h.run_steps(4);
    assert!(h.state().state.op_page.typing, "the caret is still in the field");
    h.key_press(Key::Tab);
    h.run_steps(3);
    assert_eq!(pocket_stepover(&h.state().state.op_ui.params), 0.7, "{}", status(&h));
}

/// Watched model files and holder meshes come by themselves: they do not take
/// the caret from a user who is halfway in a number. Each other command waits.
#[test]
fn what_comes_by_itself_leaves_the_caret() {
    let mut h = typed();
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::ImportFile(std::env::temp_dir().join("camcraft-doors-no-such-file.stl")));
    assert!(!st.run_queue() && !st.op_page.end_typing, "the caret stays");
    st.pending.push_back(CommandKind::SetSkipStops(true));
    assert!(st.run_queue() && st.op_page.end_typing, "a command that no list names waits");
    assert_eq!(st.pending.len(), 1);
}

fn refused_word(h: &mut H) -> bool {
    h.run_steps(2);
    h.state().state.op_page.refused_text.is_some()
}

/// Esc in the field takes the refusal back, and so does "Discard edits"; a page
/// that is opened again still has the one that was not taken back.
#[test]
fn esc_and_discard_take_the_refusal_back() {
    let mut h = pair_page(&POCKETS);
    let refuse = |h: &mut H| {
        type_in(h, "Stepover", "abc");
        h.key_press(Key::Tab);
        assert!(refused_word(h), "the refusal stands");
    };
    refuse(&mut h);
    h.get_by_label("Browser: P2").click();
    assert!(!refused_word(&mut h), "not the word of P2");
    h.get_by_label("Browser: P1").click();
    assert!(refused_word(&mut h), "still the word of P1");
    type_in(&mut h, "Stepover", "9");
    h.key_press(Key::Escape);
    assert!(!refused_word(&mut h), "Esc took it back");
    refuse(&mut h);
    h.state_mut().state.op_ui.spindle_rpm = Some(4321.0);
    h.state_mut().state.discard_page_edits();
    assert!(!refused_word(&mut h), "Discard edits took it back");
    assert!(h.query_by_label("Enter a finite number; previous value kept.").is_none(), "and the line at the field");
}

/// 50 operations with a refused text each: the list of them does not grow
/// without an end, and the open page has its own word.
#[test]
fn the_refusals_of_many_owners_stay_few() {
    use crate::egui_app::fields::{owner, refused};
    let ctx = egui::Context::default();
    for i in 0..50 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            owner::owned(ui, &format!("op{i}"), "", |ui| refused::ended_for_test(ui, egui::Id::unique(i)));
        });
        out.textures_delta.clear();
    }
    assert_eq!(refused::count_for_test(&ctx), 32);
    assert!(refused::label(&ctx, "op49").is_some());
    // A window over another page: its field is on the screen, so it is named.
    assert!(refused::label(&ctx, "the page under it").is_some());
    ctx.run_ui(egui::RawInput::default(), |_| {}).textures_delta.clear();
    assert!(refused::label(&ctx, "the page under it").is_none(), "gone with its field");
    assert!(refused::label(&ctx, "op49").is_some(), "its own page still has it, a folded group included");
    let said = [0, 1].map(|_| refused::say_once(&ctx, "op49").is_some());
    assert_eq!(said, [true, false], "a leave says it one time");
}

/// The button of an Issues row that opens the field of another operation
/// ("Open Side" of Contour2, whose generation was refused): the edits of
/// Contour1 go in first, from its draft or from its field, and then Contour2
/// opens. An edit that the document refuses keeps Contour1 open.
#[test]
fn a_field_button_in_issues_applies_the_edits_of_the_page_that_it_leaves() {
    let refused_second = || {
        let mut h = pair_page(&CONTOURS);
        let (tx, rx) = std::sync::mpsc::channel();
        h.state_mut().state.gen_jobs.run_with("Contour2", rx);
        h.run_steps(1);
        let err = camcraft_app::commands::CommandError::MachiningField { msg: "Contour2: the side is undecided".into(), field: "Side" };
        assert!(tx.send(Err(err)).is_ok());
        h.run_steps(3);
        h.state_mut().dock.unfold(&Tab::Issues);
        open(&mut h, &CONTOURS, "Contour1");
        h
    };
    let plunge = |h: &H| match params_of(h, "Contour1") {
        OpParams::Contour { plunge_feed, .. } => plunge_feed,
        other => panic!("a contour, not {other:?}"),
    };
    let edit = |h: &mut H, to: f64, down: f64| {
        let OpParams::Contour { plunge_feed, stepdown, .. } = &mut h.state_mut().state.op_ui.params else { panic!("a contour") };
        (*plunge_feed, *stepdown) = (to, down);
    };
    let mut seen = Vec::new();
    for case in ["draft", "typed", "draft and typed"] {
        let mut h = refused_second();
        let had = plunge(&h);
        if case != "typed" {
            edit(&mut h, 777.0, 1.0);
        }
        if case != "draft" {
            type_in(&mut h, "Stock to leave", "0.7");
        }
        h.get_by_label("Open Side").click_accesskit();
        h.run_steps(8);
        let want = (if case == "typed" { had } else { 777.0 }, if case == "draft" { 0.0 } else { 0.7 }, UiTarget::Operation("Contour2".into()));
        let got = (plunge(&h), stored(&h, &CONTOURS, "Contour1"), page(&h));
        if got != want {
            seen.push(format!("{case}: {got:?}, status {}", status(&h)));
        }
    }
    let mut h = refused_second();
    edit(&mut h, 777.0, -1.0);
    h.get_by_label("Open Side").click_accesskit();
    h.run_steps(8);
    if page(&h) != UiTarget::Operation("Contour1".into()) || !status(&h).contains("not applied") || plunge(&h) == 777.0 {
        seen.push(format!("refused: {:?} {} {}", page(&h), plunge(&h), status(&h)));
    }
    assert!(seen.is_empty(), "{seen:#?}");
}
