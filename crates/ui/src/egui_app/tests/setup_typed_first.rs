//! A number that is typed on the setup page and not committed, and a door that
//! is pressed before it ends: the number is in the document (one step), or the
//! page says that it was not applied. The page registers its field with the
//! one rule of the operation page (`fields::typed_first`), so the door waits.
//! Gate map: covers ui::egui_app::setup_home and ui::egui_app::fields_typed_first.
//! Provenance: our own tests; no vendor material.

use super::*;

/// One stock number is typed in the Stock group, the caret still in the field.
fn typing() -> H {
    let mut h = setups();
    target(&mut h, UiTarget::Stock);
    type_in(&mut h, "Add sides", false);
    h
}

/// The doors: the group headers, a Browser row, a ribbon button and Close.
const DOORS: [(&str, Role); 5] = [
    ("Stock group", Role::Button),
    ("Work zero group", Role::Button),
    ("Browser: Setup2", Role::Button),
    ("Simulate", Role::Button),
    ("Close", Role::Button),
];

fn door<'a>(h: &'a H, label: &'a str, role: Role) -> egui_kittest::Node<'a> {
    h.query_all_by_role_and_label(role, label).next().unwrap_or_else(|| panic!("no {label}"))
}

/// The number is in the document in one step, or the page says that it was not
/// applied; it is never lost without a word.
fn kept(h: &H, steps: usize, case: &str) {
    let done = h.state().state.history.done_len();
    // Simulate also regenerates the paths of the setup: more steps, one for the number.
    let applied = if case == "Simulate" { done > steps } else { done == steps + 1 };
    let said = status(h).contains(LEFT);
    assert!(applied || said, "{case}: lost without a word: {}", status(h));
}

/// While the number is typed, a press by a screen reader waits for the field.
#[test]
fn every_door_of_the_setup_page_waits_for_the_typed_number() {
    for (label, role) in DOORS {
        let mut h = typing();
        assert!(h.state().state.op_page.typing, "{label}: a number is typed");
        let steps = h.state().state.history.done_len();
        door(&h, label, role).click_accesskit();
        h.run_steps(1);
        assert_eq!(crate::egui_app::fields::typed_first::forget_held(&h.ctx), 1, "{label}: the press waits for the field");
        assert_eq!(h.state().state.history.done_len(), steps, "{label}: nothing ran in the frame of the press");
    }
}

/// The same doors, run to the end: the number is not lost.
#[test]
fn a_number_typed_on_the_setup_page_is_kept_or_named_at_every_door() {
    for (label, role) in DOORS {
        let mut h = typing();
        let steps = h.state().state.history.done_len();
        door(&h, label, role).click_accesskit();
        h.run_steps(8);
        kept(&h, steps, label);
    }
}

/// A press and its release in one frame, on a group header.
fn one_frame(h: &mut H) {
    let at = door(h, "Stock group", Role::Button).rect().center();
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    h.input_mut().events.extend([egui::Event::PointerMoved(at), button(true), button(false)]);
}

#[test]
fn a_press_and_release_in_one_frame_on_a_header_waits_for_the_number() {
    let mut h = typing();
    let steps = h.state().state.history.done_len();
    one_frame(&mut h);
    h.run_steps(1);
    assert_eq!(crate::egui_app::fields::typed_first::forget_held(&h.ctx), 2, "the press and its release wait");
    assert_eq!(h.state().state.history.done_len(), steps, "nothing ran in the frame of the press");
}

#[test]
fn a_press_and_release_in_one_frame_on_a_header_keeps_the_number() {
    let mut h = typing();
    let steps = h.state().state.history.done_len();
    one_frame(&mut h);
    h.run_steps(8);
    kept(&h, steps, "header by one frame");
}

/// Every number and text field of the setup page (all groups and all their
/// "Advanced" parts open): while it has the caret, the page has registered it
/// with the typed-first rule, as the operation page does.
#[test]
fn every_field_of_the_setup_page_is_registered_while_it_has_the_caret() {
    let mut h = setups();
    target(&mut h, UiTarget::Stock);
    h.state_mut().state.setup_groups.all = true;
    h.state_mut().state.setup_groups.all_more = true;
    h.run_steps(4);
    let count = fields(&h, false).len();
    assert!(count > 8, "the page has its fields: {count}");
    let mut wrong = Vec::new();
    for i in 0..count {
        let all = fields(&h, false);
        let Some((rect, label, _)) = all.get(i).cloned() else { break };
        press(&mut h, rect.center());
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(1);
        h.event(egui::Event::Text(TYPED.into()));
        h.run_steps(2);
        let st = &h.state().state.op_page;
        let focused = h.ctx.memory(|m| m.focused()).is_some();
        if focused && !st.typing_here {
            wrong.push(format!("{label} ({i})"));
        }
        press(&mut h, egui::pos2(3.0, 1397.0));
    }
    assert!(wrong.is_empty(), "not registered: {wrong:?}");
}
