//! The harness's own unnamed-widget check (egui_app/test_harness.rs): an
//! unnamed button and an unnamed splitter fail it. #5229: it skips
//! nothing any more (the old dock's unnamed handles are gone).
//! Provenance: our own accessibility law over the AccessKit tree.

use super::*;
use crate::egui_app::test_harness::unnamed_widgets;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

/// An unnamed widget of our own.
fn unnamed_button(ui: &mut egui::Ui) {
    ui.add(egui::Button::new(""));
}

#[test]
#[should_panic(expected = "1 widget(s) lack accessible name")]
fn an_unnamed_button_fails_the_harness_check() {
    let mut h = Harness::builder().build_ui(unnamed_button);
    h.run();
}

#[test]
fn the_harness_check_lists_an_unnamed_button_and_an_unnamed_splitter() {
    let h = Harness::builder().with_accessibility_check(false).build_ui(|ui| {
        unnamed_button(ui);
        // An unnamed splitter.
        let r = ui.allocate_response(egui::vec2(4.0, 40.0), egui::Sense::click_and_drag());
        r.widget_info(|| egui::WidgetInfo::new(Role::Splitter));
    });
    let found = unnamed_widgets(&h);
    assert_eq!(found.len(), 2, "the button and the splitter: {found:?}");
    assert!(found.iter().any(|l| l.starts_with("Button")), "{found:?}");
    assert!(found.iter().any(|l| l.starts_with("Splitter")), "{found:?}");
}

/// #5229: the seeded shell, its cards, tabs and resize handles drawn by
/// the kit's panel host, has no unnamed input widget: no skip rule needed.
#[test]
fn the_shell_has_no_unnamed_widget_and_no_skip_rule() {
    let h = shell_harness();
    let splitters = h.root().children_recursive().map(|n| n.accesskit_node()).filter(|n| n.role() == Role::Splitter).count();
    assert!(unnamed_widgets(&h).is_empty(), "{:?} ({splitters} splitters)", unnamed_widgets(&h));
}
