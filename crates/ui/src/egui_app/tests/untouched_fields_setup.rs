//! #5038: the direct number fields of the setup pages (part alignment,
//! the relative turn, the cylinder landing angle, the sheet job and the
//! workholding rpm). Each is clicked in and left by Tab without typing:
//! the field's number keeps its bits and the command history does not
//! change.
//! Provenance: our own keyboard tests over the shipping pages.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::untouched_fields::{Leave, click_in_and_out};
use super::*;

/// The accessible name of the spin button named `row`, as AccessKit
/// gives it (a row label keeps its indent).
fn spin_name<S>(h: &Harness<'_, S>, row: &str) -> String {
    h.query_all_by_role(Role::SpinButton)
        .find_map(|n| n.accesskit_node().label().filter(|l| l.trim() == row).map(|l| l.to_string()))
        .unwrap_or_else(|| panic!("a spin button named {row:?}"))
}

#[test]
fn setup_turn_fields_left_untouched_send_no_command() {
    let mut state = super::setup_row_names::two_setups();
    state.pending.push_back(CommandKind::SetSetupRelative {
        setup: "Setup2".into(),
        to: Some("Setup1".into()),
        angles: [12.345_678_9, 0.0, -33.333_333_333],
    });
    state.drain_actions();
    let mut h = Harness::builder().with_size(egui::vec2(700.0, 600.0)).build_ui_state(super::setup_row_names::rows, state);
    h.run_steps(2);
    let held = camcraft_app::setup_relative::angles(&h.state().world, "Setup2");
    for label in ["Turn X", "Turn from previous X", "Turn from previous Z"] {
        let done = h.state().history.done_len();
        click_in_and_out(&mut h, label, 0, Leave::Tab, "");
        assert_eq!(h.state().history.done_len(), done, "{label}: history");
        assert!(h.state().pending.is_empty(), "{label}: no command queued");
    }
    assert_eq!(camcraft_app::setup_relative::angles(&h.state().world, "Setup2"), held);
}

/// The Settings page's direct fields: the landing angle, the sheet job
/// rows and (on a lathe) the workholding rpm.
#[test]
fn settings_page_number_fields_left_untouched_send_no_command() {
    let mut h = super::setup_settings_page::setups(1, "Setup1");
    super::setup_settings_page::open(&mut h, "Setup1");
    // The landing angle stands under the "Cylinder angle" way to orient.
    h.get_by_role_and_label(Role::ComboBox, "Plane orientation").scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::ComboBox, "Plane orientation").click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Cylinder angle").click();
    h.run_steps(3);
    // #5038 red check: each field holds more digits than it shows.
    left_untouched(&mut h, &[("Angle after landing", "12.3456789"), ("Sheet length (X)", "87.123456789")]);
    // The workholding rpm stands on a lathe's setup.
    {
        let st = &mut h.state_mut().state;
        let lathe = camcraft_app::machine::Machine { kind: Some("lathe".into()), ..Default::default() };
        let load = camcraft_app::commands::LoadMachine::new(&st.world, "lathe.mch".into(), Some(lathe));
        st.history.execute(&st.world, load.expect("a lathe"));
    }
    h.run_steps(3);
    left_untouched(&mut h, &[(crate::egui_app::setup_workholding_row::ROW_LABEL.trim(), "2345.6789123")]);
}

fn left_untouched(h: &mut Harness<'static, ShellUi>, rows: &[(&str, &str)]) {
    for (row, digits) in rows {
        let label = &spin_name(h, row);
        super::untouched_fields::type_digits(h, label, 0, digits);
        h.run_steps(3);
        let done = h.state().state.history.done_len();
        click_in_and_out(h, label, 0, Leave::Tab, "");
        assert_eq!(h.state().state.history.done_len(), done, "{label}: history");
        assert!(h.state().state.pending.is_empty(), "{label}: no command queued");
    }
}
