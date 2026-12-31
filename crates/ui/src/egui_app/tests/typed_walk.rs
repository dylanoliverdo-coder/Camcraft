//! Every control of the window, pressed as a screen reader does while a number
//! is typed on the operation page. The controls come from the window itself, so
//! a new button, row or menu is in this test on the day that it is drawn.
//! Gate map: covers ui::egui_app::fields_typed_first and ui::egui_app::op_page.
//! Provenance: our own tests; no vendor material.

use super::typed_leaves::{POCKETS, pair_page_in, pocket_stepover, type_in};
use super::*;

type H = Harness<'static, ShellUi>;

/// The window with the pocket page and 0.7 in its field; its commands stay in the
/// queue, so that no control opens a dialog of the system.
fn undrained() -> H {
    let h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame_undrained, ShellUi::seeded());
    let mut h = pair_page_in(h, &POCKETS);
    h.state_mut().state.drain_actions();
    h.state_mut().dock.unfold(&Tab::Issues);
    h.run_steps(3);
    type_in(&mut h, "Stepover", "0.7");
    h
}

/// The controls of the window that a screen reader can press, but the field.
fn controls(h: &H) -> Vec<(String, egui::accesskit::ActionRequest)> {
    use egui_kittest::kittest::NodeT;
    let action = egui::accesskit::Action::Click;
    h.root()
        .children_recursive()
        .map(|n| n.accesskit_node())
        .filter(|n| n.data().supports_action(action) && !n.is_disabled() && !n.is_focused())
        .map(|n| {
            let (target_node, target_tree) = n.locate();
            let name = format!("{:?} {:?}", n.role(), n.label().unwrap_or_default());
            (name, egui::accesskit::ActionRequest { action, target_node, target_tree, data: None })
        })
        .collect()
}

/// Every control that the window offers, found in the window and not on a list:
/// each is pressed as a screen reader does while 0.7 is typed. In the frame of
/// the press the number goes to the draft of its page and nothing else happens;
/// the control itself runs in the next frame (`typed_doors` has the ends).
#[test]
fn every_control_of_the_window_waits_for_the_typed_number() {
    let mut h = undrained();
    let all: Vec<String> = controls(&h).into_iter().map(|(name, _)| name).collect();
    let count = all.len();
    assert!(count > 60, "the window has its controls: {count}");
    let mut wrong = Vec::new();
    for (i, name) in all.iter().enumerate() {
        // The same control: the window can have one less after the first press.
        let nth = all.iter().take(i).filter(|n| *n == name).count();
        let find = |h: &H| controls(h).into_iter().filter(|(n, _)| n == name).nth(nth);
        let request = find(&h).or_else(|| {
            h = undrained();
            find(&h)
        });
        let Some((_, request)) = request else { panic!("{name} is gone") };
        let steps = h.state().state.history.done_len();
        assert_eq!(pocket_stepover(&h.state().state.op_ui.params), 2.0, "{name}: 0.7 is only in the field");
        h.input_mut().events.push(egui::Event::AccessKitActionRequest(request));
        h.run_steps(1);
        let st = &h.state().state;
        let drafted = st.op_ui.name == "P1" && pocket_stepover(&st.op_ui.params) == 0.7;
        let ran = !st.pending.is_empty() || !st.op_page.left.is_empty() || st.history.done_len() != steps;
        let waits = crate::egui_app::fields::typed_first::forget_held(&h.ctx);
        if !drafted || ran || waits != 1 {
            wrong.push(format!("{name}: in the draft {drafted}, something ran {ran}, {waits} waiting"));
            h = undrained();
            continue;
        }
        // As it was: the old number, and 0.7 typed again.
        if let OpParams::Pocket { stepover, .. } = &mut h.state_mut().state.op_ui.params {
            *stepover = 2.0;
        }
        type_in(&mut h, "Stepover", "0.7");
    }
    assert!(wrong.is_empty(), "{} of {count}: {wrong:#?}", wrong.len());
}
