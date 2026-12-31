//! #9288: a negative "Extend past open edges" is refused at Apply, not turned
//! into Off. Provenance: our own keyboard test over the shipping page.

use camcraft_app::model;
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::super::dialog_tests::{face, opened, page};
use crate::egui_app::test_harness::Harness;
use crate::state::{ErrorScope, State};

const EXTEND: &str = "Extend past open edges";

fn field<'a>(h: &'a Harness<'static, State>, role: Role) -> egui_kittest::Node<'a> {
    let label = h.get_by_role_and_label(Role::Label, EXTEND).rect();
    h.query_all_by_role(role)
        .find(|n| (n.rect().center().y - label.center().y).abs() < 3.0)
        .expect("control on the labelled row")
}

fn stored(h: &Harness<'static, State>) -> f64 {
    let st = h.state();
    let entity = model::find_by_name(&st.world, "Op").expect("operation entity");
    model::operation_of(&st.world, &entity).expect("operation").area.extension
}

fn type_and_apply(h: &mut Harness<'static, State>, text: &str) {
    field(h, Role::SpinButton).click();
    h.run();
    field(h, Role::SpinButton).type_text(text);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(2);
    apply(h);
}

fn apply(h: &mut Harness<'static, State>) {
    h.get_by_label("Apply").click();
    h.run_steps(2);
    h.state_mut().drain_actions();
    h.run_steps(2);
}

#[test]
fn negative_extension_is_refused_by_name_and_the_stored_value_stays() {
    let mut state = opened(face());
    state.op_tab = super::super::op_tabs::SEC_GEO;
    let mut h = page(state);
    h.run();
    h.get_by_label("Boundary").click();
    h.run_steps(2);
    field(&h, Role::CheckBox).click();
    h.run_steps(2);
    apply(&mut h);
    assert_eq!(stored(&h), 2.0);

    type_and_apply(&mut h, "-1");
    assert_eq!(stored(&h), 2.0, "the value of before stays");
    assert_eq!(h.state().op_ui.area.extension, -1.0, "the page keeps what was typed");
    let why = h.state().error_for(ErrorScope::Operation).expect("a refusal");
    assert!(why.contains("Extend past open edges (extension) must be 0 or more"), "{why}");

    type_and_apply(&mut h, "3");
    assert_eq!(stored(&h), 3.0, "a corrected value applies");
    assert_eq!(h.state().error_for(ErrorScope::Operation), None);
}
