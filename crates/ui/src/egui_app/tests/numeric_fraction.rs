//! #5956: typed fractions in numeric fields (SolidCraft kit `parse_number`
//! since rev feb7a6ce) commit their value in the field's display unit; a
//! fraction that is not a finite number is refused by name.
//! Provenance: our own keyboard tests over the shipping numeric field.

use super::super::dialog_tests::{face, opened, page};
use super::*;
use egui::accesskit::Role;

const SPACING: &str = "Stepover (Y spacing)";
const REFUSAL: &str = "Enter a finite number; previous value kept.";

fn spacing(st: &State) -> f64 {
    match st.op_ui.params {
        OpParams::Face { stepover, .. } => stepover,
        _ => panic!("Facing parameters"),
    }
}

fn row<'a>(h: &'a Harness<'static, State>) -> egui_kittest::Node<'a> {
    let bounds = h.get_by_role_and_label(Role::Label, SPACING).rect();
    h.query_all_by_role(Role::SpinButton)
        .find(|n| (n.rect().center().y - bounds.center().y).abs() < 3.0)
        .expect("stepover field on the labelled row")
}

/// Type `text` into Facing's stepover (stored 3 mm) in `unit` and press Enter.
fn typed(unit: Unit, text: &str) -> Harness<'static, State> {
    let mut state = opened(face());
    state.pending.push_back(CommandKind::SetUnits(unit));
    state.drain_actions();
    state.op_tab = super::super::op_tabs::SEC_PASSES;
    let mut h = page(state);
    h.run();
    row(&h).click();
    h.run();
    row(&h).type_text(text);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(2);
    h
}

#[test]
fn a_typed_fraction_commits_its_value_in_the_display_unit() {
    for (unit, text, mm) in [
        (Unit::Millimeters, "3/4", 0.75),
        (Unit::Millimeters, "1 1/2", 1.5),
        // An inch field reads the fraction in inches: 3/4 in is 19.05 mm.
        (Unit::Inches, "3/4", 19.05),
    ] {
        let h = typed(unit, text);
        assert!((spacing(h.state()) - mm).abs() < 1e-9, "{text:?} in {unit:?} commits {mm} mm, got {}", spacing(h.state()));
        assert!(h.query_by_label(REFUSAL).is_none(), "{text:?} is a value, not a refusal");
    }
}

#[test]
fn a_fraction_that_is_not_a_finite_number_is_refused_by_name() {
    for text in ["3/0", "1/2/3", "1e308/1e-308"] {
        let h = typed(Unit::Millimeters, text);
        assert_eq!(spacing(h.state()), 3.0, "{text:?} keeps the previous value");
        assert!(h.query_by_label(REFUSAL).is_some(), "named refusal for {text:?}");
    }
}

#[test]
fn a_typed_fraction_keeps_the_field_range() {
    for (text, expected) in [("3/4", 0.75), ("3/2", 1.0)] {
        let mut h = Harness::builder().with_size(Vec2::new(300.0, 100.0)).build_ui_state(
            |ui, value: &mut f64| {
                let label = ui.label("Value").id;
                // The shipping ranged field (`numeric::add` with a range).
                crate::egui_app::layout::named_by(ui, label, |ui| super::super::fields::int_range_row(ui, value, 0.0..=1.0))
            },
            0.5,
        );
        h.run();
        h.get_by_role(Role::SpinButton).click();
        h.run();
        h.get_by_role(Role::SpinButton).type_text(text);
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(2);
        assert!((*h.state() - expected).abs() < 1e-9, "{text:?} in 0..=1 commits {expected}, got {}", h.state());
    }
}
