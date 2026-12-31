//! Pending numeric placement edits commit before the profile action.
//! Provenance: our own UI command and undo tests.

use super::*;
use egui_kittest::kittest::NodeT;

#[test]
fn place_profile_commits_pending_numeric_text_on_direct_click() {
    let mut h = stock_only();
    h.state_mut().state.ui_target = UiTarget::Stock;
    place(&mut h, bytes("plate.dxf", Some(4)), None);
    h.run();
    // #5962: under the kit's section headers the field can sit below the
    // pane's visible area; a user scrolls to it before the click.
    h.get_by_role_and_label(egui::accesskit::Role::Label, "Profile X").scroll_to_me();
    h.run();
    let bounds = h
        .get_by_role_and_label(egui::accesskit::Role::Label, "Profile X")
        .rect();
    let x_field = h
        .query_all_by_role(egui::accesskit::Role::SpinButton)
        .find(|n| (n.rect().center().y - bounds.center().y).abs() < 3.0)
        .expect("Profile X numeric field");
    x_field.click();
    h.run();
    let bounds = h
        .get_by_role_and_label(egui::accesskit::Role::Label, "Profile X")
        .rect();
    h.query_all_by_role(egui::accesskit::Role::SpinButton)
        .find(|n| (n.rect().center().y - bounds.center().y).abs() < 3.0)
        .expect("Profile X numeric field")
        .type_text("1.5");
    h.run_steps(2);
    let at = |h: &Harness<'static, ShellUi>| {
        let w = &h.state().state.world;
        sketch::find(w, "plate")
            .and_then(|(e, _)| model::transform_of(w, &e))
            .and_then(sketch::face_placement)
    };
    assert_eq!(at(&h), Some((0.0, 0.0, 0.0)), "typing waits for numeric commit");
    h.get_by_label("Place profile").scroll_to_me();
    h.run();
    h.get_by_label("Place profile").click();
    h.run();
    assert_eq!(at(&h), Some((1.5, 0.0, 0.0)), "Place profile uses the pending text");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!(at(&h), Some((0.0, 0.0, 0.0)), "one undo restores the placement");
}

#[test]
fn each_profile_field_is_named_by_its_row_label() {
    // #1119: the profile grid draws its own labels; each field takes its row's label as its name.
    let mut h = stock_only();
    h.state_mut().state.ui_target = UiTarget::Stock;
    place(&mut h, bytes("plate.dxf", Some(4)), None);
    h.run();
    for label in ["Profile X", "Profile Y", "Profile angle (deg)"] {
        let id = h.get_by_role_and_label(egui::accesskit::Role::Label, label).accesskit_node().id();
        let named = h
            .query_all_by_role(egui::accesskit::Role::SpinButton)
            .filter(|n| n.accesskit_node().labelled_by().any(|l| l.id() == id))
            .count();
        assert_eq!(named, 1, "one field is named by {label:?}");
    }
}

#[test]
fn place_profile_in_inches_converts_typed_profile_x_to_mm() {
    let mut h = stock_only();
    {
        let st = &mut h.state_mut().state;
        st.ui_target = UiTarget::Stock;
        st.pending.push_back(CommandKind::SetUnits(Unit::Inches));
        st.drain_actions();
    }
    place(&mut h, bytes("plate.dxf", Some(4)), None);
    h.run();
    super::super::untouched_fields::type_digits(&mut h, "Profile X", 0, "1");
    h.get_by_label("Place profile").click();
    h.run();
    let at = |h: &Harness<'static, ShellUi>| {
        let w = &h.state().state.world;
        sketch::find(w, "plate")
            .and_then(|(e, _)| model::transform_of(w, &e))
            .and_then(sketch::face_placement)
    };
    assert_eq!(at(&h), Some((25.4, 0.0, 0.0)), "1 inch in Profile X stores 25.4 mm (status={})", h.state().state.status);
    assert!(
        h.query_by_label("profile 'plate' extends 2.18 in (55.4 mm) off the stock top").is_some(),
        "inch document also displays the off-stock warning on the Stock page"
    );
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!(at(&h), Some((0.0, 0.0, 0.0)), "one undo restores the placement");
}
