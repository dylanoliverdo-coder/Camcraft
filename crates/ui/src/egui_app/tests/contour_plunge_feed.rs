//! #4603: baseline behavior of the native Contour Plunge feed control.
//! Provenance: Camcraft's shell harness and unit-lens tests.

use egui::accesskit::Role;

use super::*;

const OP: &str = "Contour1";
const FIELD: &str = "Plunge feed";
const ORIGINAL: f64 = 123.456_789_123;

fn plunge_feed(params: &OpParams) -> f64 {
    match params {
        OpParams::Contour { plunge_feed, .. } => *plunge_feed,
        _ => panic!("expected Contour parameters"),
    }
}

fn live_params(h: &Harness<'static, ShellUi>) -> OpParams {
    let st = &h.state().state;
    let entity = model::find_by_name(&st.world, OP).expect("seeded Contour");
    model::operation_of(&st.world, &entity)
        .expect("Contour operation")
        .params
}

fn assert_native_plunge_feed(unit: Unit, entered: &str, expected_mm_per_min: f64) {
    let mut h = shell_harness();
    let mut params = live_params(&h);
    let OpParams::Contour {
        plunge_feed: rate, ..
    } = &mut params
    else {
        panic!("expected Contour parameters");
    };
    *rate = ORIGINAL;
    let pending = &mut h.state_mut().state.pending;
    pending.push_back(CommandKind::EditOperationParams {
        name: OP.into(),
        params,
    });
    pending.push_back(CommandKind::SetUnits(unit));
    h.run();
    assert_eq!(h.state().state.units(), unit);

    crate::egui_app::op_page::advanced::open_all(&h.ctx); // ops proposal 3.1
    h.get_by_label("Tool group").click(); // #5502: the group
    h.run();
    h.get_by_role_and_label(Role::SpinButton, FIELD)
        .scroll_to_me();
    h.run_steps(3);
    let original_bits = ORIGINAL.to_bits();
    let history_before = h.state().state.history.done_len();
    let spin = h.get_by_role_and_label(Role::SpinButton, FIELD);
    assert!(
        spin.value()
            .is_some_and(|value| value.ends_with(unit.feed_suffix()))
    );
    assert_eq!(plunge_feed(&live_params(&h)).to_bits(), original_bits);
    assert_eq!(
        plunge_feed(&h.state().state.op_ui.params).to_bits(),
        original_bits
    );

    spin.click();
    h.run();
    let spin = h.get_by_role_and_label(Role::SpinButton, FIELD);
    assert!(spin.is_focused());
    spin.type_text("not a number");
    h.run();
    assert_eq!(
        plunge_feed(&h.state().state.op_ui.params).to_bits(),
        original_bits
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_role_and_label(Role::SpinButton, FIELD)
        .type_text(entered);
    h.run();
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(
        plunge_feed(&h.state().state.op_ui.params).to_bits(),
        expected_mm_per_min.to_bits()
    );
    assert_eq!(plunge_feed(&live_params(&h)).to_bits(), original_bits);
    assert_eq!(h.state().state.history.done_len(), history_before);

    h.get_by_label("Apply").scroll_to_me();
    h.run();
    h.get_by_label("Apply").click();
    h.run();
    assert_eq!(
        plunge_feed(&live_params(&h)).to_bits(),
        expected_mm_per_min.to_bits()
    );
    assert_eq!(h.state().state.history.done_len(), history_before + 1);

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!(plunge_feed(&live_params(&h)).to_bits(), original_bits);
    assert_eq!(h.state().state.history.done_len(), history_before);
}

#[test]
fn native_contour_plunge_feed_preserves_and_edits_metric_values() {
    assert_native_plunge_feed(Unit::Millimeters, "125.5", 125.5);
}

#[test]
fn native_contour_plunge_feed_preserves_and_edits_imperial_values() {
    assert_native_plunge_feed(Unit::Inches, "5.5", 139.7);
}

/// A stock-to-leave with more precision than the field shows.
const ORIGINAL_STOCK: f64 = 0.123_456_789_123;

fn stock_to_leave(params: &OpParams) -> f64 {
    match params {
        OpParams::Contour { stock_to_leave, .. } => *stock_to_leave,
        _ => panic!("expected Contour parameters"),
    }
}

/// How a focused field is left without typing.
#[derive(Clone, Copy, Debug)]
enum Leave {
    Tab,
    Enter,
    Escape,
    ClickAway,
}

/// Focus `field` on `tab`, leave it without typing, and check that the draft and the live
/// value keep their bits and that nothing enters the history. SolidCraft's patched egui
/// `DragValue` re-parsed its rounded display text on focus loss before
/// `camcraft/number-field-focus-loss` (0.1 mm in inches became 0.09906 mm).
fn assert_untouched_field_keeps_bits(
    unit: Unit,
    tab: &str,
    field: &str,
    read: fn(&OpParams) -> f64,
) {
    for leave in [Leave::Tab, Leave::Enter, Leave::Escape, Leave::ClickAway] {
        let mut h = shell_harness();
        let mut params = live_params(&h);
        let OpParams::Contour {
            plunge_feed,
            stock_to_leave,
            ..
        } = &mut params
        else {
            panic!("expected Contour parameters");
        };
        *plunge_feed = ORIGINAL;
        *stock_to_leave = ORIGINAL_STOCK;
        let pending = &mut h.state_mut().state.pending;
        pending.push_back(CommandKind::EditOperationParams {
            name: OP.into(),
            params,
        });
        pending.push_back(CommandKind::SetUnits(unit));
        h.run();
        let original = read(&live_params(&h)).to_bits();

        // #5502: open only the field's group (the Contour folds the rest).
        let sec = if tab == "Passes" { super::super::op_tabs::SEC_PASSES } else { super::super::op_tabs::SEC_FEEDS };
        let st = &mut h.state_mut().state;
        st.op_groups.show_only(camcraft_app::operation::OpType::Contour, sec);
        st.op_tab = sec;
        crate::egui_app::op_page::advanced::open_all(&h.ctx); // ops proposal 3.1
        h.run();
        h.get_by_role_and_label(Role::SpinButton, field)
            .scroll_to_me();
        h.run_steps(3);
        let history_before = h.state().state.history.done_len();

        h.get_by_role_and_label(Role::SpinButton, field).click();
        h.run();
        assert!(
            h.get_by_role_and_label(Role::SpinButton, field)
                .is_focused()
        );
        match leave {
            Leave::Tab => h.key_press(Key::Tab),
            Leave::Enter => h.key_press(Key::Enter),
            Leave::Escape => h.key_press(Key::Escape),
            // A click on another group's header: the field's own header
            // would fold its group. Scroll it clear of the sticky footer first.
            Leave::ClickAway => {
                h.get_by_label("Accuracy and output").scroll_to_me();
                h.run();
                h.get_by_label("Accuracy and output").click();
            }
        }
        h.run_steps(3);
        let case = format!("{unit:?} {field} {leave:?}");
        // A click on another group may scroll the field out of the pane (#5889).
        let field_node = h.query_by_role_and_label(Role::SpinButton, field);
        let left = if matches!(leave, Leave::ClickAway) { field_node.is_none_or(|n| !n.is_focused()) } else { field_node.is_some_and(|n| !n.is_focused()) };
        assert!(left, "{case}: the field is left");
        assert_eq!(
            read(&h.state().state.op_ui.params).to_bits(),
            original,
            "{case}: draft"
        );
        assert_eq!(read(&live_params(&h)).to_bits(), original, "{case}: live");
        assert_eq!(
            h.state().state.history.done_len(),
            history_before,
            "{case}: history"
        );
    }
}

#[test]
fn untouched_contour_plunge_feed_keeps_its_bits_metric() {
    assert_untouched_field_keeps_bits(Unit::Millimeters, "Tool group", FIELD, plunge_feed);
}

#[test]
fn untouched_contour_plunge_feed_keeps_its_bits_imperial() {
    assert_untouched_field_keeps_bits(Unit::Inches, "Tool group", FIELD, plunge_feed);
}

#[test]
fn untouched_contour_stock_to_leave_keeps_its_bits_metric() {
    assert_untouched_field_keeps_bits(
        Unit::Millimeters,
        "Passes",
        "Stock to leave",
        stock_to_leave,
    );
}

#[test]
fn untouched_contour_stock_to_leave_keeps_its_bits_imperial() {
    assert_untouched_field_keeps_bits(Unit::Inches, "Passes", "Stock to leave", stock_to_leave);
}
