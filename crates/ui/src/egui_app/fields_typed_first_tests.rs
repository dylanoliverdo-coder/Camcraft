//! The rule by itself, on a window of one number field with a button before it
//! and one behind it: whatever presses the button, and in however many frames,
//! the button reads the typed number.
//! Provenance: our own tests; no vendor material.

use egui::{Event, Key, Modifiers, PointerButton, accesskit};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

#[derive(Default)]
struct Page {
    number: f64,
    /// What the buttons read, and the caret at that moment.
    read: Vec<(&'static str, f64)>,
}

fn window(rule: bool) -> Harness<'static, Page> {
    let mut h = Harness::builder().with_size(egui::vec2(400.0, 200.0)).build_ui_state(
        move |ui, page: &mut Page| {
            if rule {
                super::install(ui.ctx());
            }
            if ui.button("Before").clicked() {
                page.read.push(("Before", page.number));
            }
            let field = super::super::numeric::Field::new(0.1);
            let r = super::super::numeric::add(ui, &mut page.number, super::super::numeric::UNBOUNDED, field);
            let id = r.id;
            super::super::named(r, "Number");
            super::note(ui.ctx(), ui.memory(|m| m.focused()).filter(|f| *f == id));
            if ui.button("Behind").clicked() {
                page.read.push(("Behind", page.number));
            }
        },
        Page { number: 2.0, ..Page::default() },
    );
    h.run_steps(2);
    h
}

fn caret(h: &mut Harness<'static, Page>) {
    h.get_by_label("Number").click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(2);
}

fn click_event(h: &Harness<'static, Page>, label: &str) -> Event {
    let (target_node, target_tree) = h.get_by_label(label).accesskit_node().locate();
    Event::AccessKitActionRequest(accesskit::ActionRequest { action: accesskit::Action::Click, target_node, target_tree, data: None })
}

fn mouse(h: &Harness<'static, Page>, label: &str, pressed: bool) -> Event {
    let pos = h.get_by_label(label).rect().center();
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::default() }
}

/// All `events` in one frame, and then some frames without one.
fn in_one_frame(h: &mut Harness<'static, Page>, events: Vec<Event>) {
    h.input_mut().events.extend(events);
    h.run_steps(5);
}

#[test]
fn a_screen_readers_click_reads_the_typed_number() {
    for label in ["Before", "Behind"] {
        let mut h = window(true);
        caret(&mut h);
        in_one_frame(&mut h, vec![Event::Text("0.7".into())]);
        let click = click_event(&h, label);
        in_one_frame(&mut h, vec![click]);
        assert_eq!(h.state().read, [(label, 0.7)], "one click, one run, with the number");
    }
}

/// The text and the click come in one frame: the text gets to the field first.
#[test]
fn text_and_a_click_in_one_frame_keep_their_order() {
    let mut h = window(true);
    caret(&mut h);
    let click = click_event(&h, "Before");
    in_one_frame(&mut h, vec![Event::Text("0.7".into()), click]);
    assert_eq!(h.state().read, [("Before", 0.7)]);
}

/// A tap: press and release in one frame, on a button that draws before the field.
#[test]
fn a_press_and_release_in_one_frame_read_the_typed_number() {
    for label in ["Before", "Behind"] {
        let mut h = window(true);
        caret(&mut h);
        in_one_frame(&mut h, vec![Event::Text("0.7".into())]);
        let events = vec![Event::PointerMoved(h.get_by_label(label).rect().center()), mouse(&h, label, true), mouse(&h, label, false)];
        in_one_frame(&mut h, events);
        assert_eq!(h.state().read, [(label, 0.7)]);
    }
}

/// Text that is halfway a number does not get to the draft, and does not stop
/// the button.
#[test]
fn halfway_text_does_nothing_to_the_draft() {
    for text in [".", "-", "abc"] {
        let mut h = window(true);
        caret(&mut h);
        in_one_frame(&mut h, vec![Event::Text(text.into())]);
        assert_eq!(h.state().number, 2.0, "{text}: typed and not in the draft");
        let click = click_event(&h, "Behind");
        in_one_frame(&mut h, vec![click]);
        assert_eq!(h.state().read, [("Behind", 2.0)], "{text}");
    }
}

/// Without a caret in a field nothing waits, and a request for the field itself
/// (a number that a screen reader sets) or a scroll does not take the caret.
#[test]
fn what_is_no_press_of_another_control_does_not_wait() {
    let mut h = window(true);
    let click = click_event(&h, "Before");
    h.input_mut().events.push(click);
    h.run_steps(1);
    assert_eq!(h.state().read, [("Before", 2.0)], "it runs in its own frame");

    caret(&mut h);
    let Event::AccessKitActionRequest(mut scroll) = click_event(&h, "Before") else { panic!("a request") };
    scroll.action = accesskit::Action::ScrollIntoView;
    let own = click_event(&h, "Number");
    in_one_frame(&mut h, vec![Event::Text("0.7".into()), Event::AccessKitActionRequest(scroll), own]);
    assert_eq!(h.state().number, 2.0, "still typing");
    assert!(super::super::numeric::editing_ctx(&h.ctx), "the caret is still in the field");
}

/// A field that takes the caret again each frame does not hold a click for ever.
#[test]
fn a_click_never_waits_two_times() {
    let mut h = Harness::builder().with_size(egui::vec2(400.0, 200.0)).build_ui_state(
        |ui, page: &mut Page| {
            super::install(ui.ctx());
            let mut text = String::new();
            let r = super::super::named(ui.text_edit_singleline(&mut text), "Name");
            r.request_focus();
            super::note(ui.ctx(), Some(r.id));
            if ui.button("Behind").clicked() {
                page.read.push(("Behind", page.number));
            }
        },
        Page::default(),
    );
    h.run_steps(3);
    let click = click_event(&h, "Behind");
    in_one_frame(&mut h, vec![click]);
    assert_eq!(h.state().read.len(), 1);
}

/// A field of a window over the page is not a field of the page.
#[test]
fn a_field_of_a_window_over_the_page_is_the_windows() {
    let mut h = Harness::builder().with_size(egui::vec2(400.0, 200.0)).build_ui_state(
        |ui, seen: &mut Vec<bool>| {
            let mut text = String::new();
            let own = super::super::named(ui.text_edit_singleline(&mut text), "Page").id;
            let mut over = None;
            egui::Window::new("Over").fixed_pos(egui::pos2(10.0, 10.0)).show(ui.ctx(), |ui| {
                over = Some(super::super::named(ui.text_edit_singleline(&mut text), "Window").id);
            });
            let pane = ui.ctx().content_rect();
            *seen = [Some(own), over].into_iter().flatten().map(|id| super::on_page(ui, pane, id)).collect();
        },
        Vec::new(),
    );
    h.run_steps(3);
    assert_eq!(*h.state(), [true, false]);
}

/// The control: without the rule the click reads the old number.
#[test]
fn without_the_rule_the_click_reads_the_old_number() {
    let mut h = window(false);
    caret(&mut h);
    in_one_frame(&mut h, vec![Event::Text("0.7".into())]);
    let click = click_event(&h, "Before");
    in_one_frame(&mut h, vec![click]);
    assert_eq!(h.state().read, [("Before", 2.0)]);
}
