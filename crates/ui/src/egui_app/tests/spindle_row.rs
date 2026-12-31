//! #225: the Feeds tab shows the op tool's spindle speed in an editable
//! row with an rpm / surface speed switch. Provenance: our own page law.

use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use super::*;

#[test]
fn the_feeds_tab_offers_the_spindle_speed_and_its_unit_switch() {
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_label("Tool group").click();
    harness.run();
    assert!(harness.query_by_label("Spindle speed").is_some(), "the row stands on the Feeds tab");
    assert!(!harness.state().state.spindle_as_vc);
    // By AccessKit, not by place: the row can sit under the fold (#4484).
    harness.get_by_label("rpm").click_accesskit();
    harness.run();
    assert!(harness.state().state.spindle_as_vc, "the switch shows surface speed");
    assert!(harness.query_by_label("surface").is_some(), "the switch now reads 'surface'");
}

#[test]
fn operation_spindle_speed_is_blank_by_default_edits_and_clears() {
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_label("Tool group").click();
    harness.run();
    let op_name = harness.state().state.op_ui.name.clone();
    assert!(harness.query_by_label("Operation spindle speed").is_some(), "op override row on Feeds tab");
    let op_before = camcraft_app::model::find_by_name(&harness.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&harness.state().state.world, &e))
        .expect("live op");
    assert_eq!(op_before.spindle_rpm, None, "blank by default");

    // Typing a speed is an edit of the page; Apply commits it without changing Tool::rpm.
    let tool_rpm_before = camcraft_app::model::find_by_name(&harness.state().state.world, &op_before.tool)
        .and_then(|e| camcraft_app::model::tool_of(&harness.state().state.world, &e))
        .expect("tool")
        .rpm;
    let field = harness.get_by_label("Operation spindle speed");
    field.focus();
    field.type_text("4800");
    harness.key_press(egui::Key::Enter);
    harness.run();
    apply(&mut harness);

    let op_after = camcraft_app::model::find_by_name(&harness.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&harness.state().state.world, &e))
        .expect("live op after edit");
    assert_eq!(op_after.spindle_rpm, Some(4800.0));
    let tool_rpm_after = camcraft_app::model::find_by_name(&harness.state().state.world, &op_after.tool)
        .and_then(|e| camcraft_app::model::tool_of(&harness.state().state.world, &e))
        .expect("tool")
        .rpm;
    assert_eq!(tool_rpm_after, tool_rpm_before, "tool speed stays unchanged for other operations");

    // Clear button restores None.
    let row_y = harness.get_by_label("Operation spindle speed").rect().center().y;
    let clear = harness
        .get_all_by_label("Clear")
        .min_by(|a, b| (a.rect().center().y - row_y).abs().total_cmp(&(b.rect().center().y - row_y).abs()))
        .expect("spindle clear button");
    clear.click_accesskit();
    harness.run_steps(3);
    apply(&mut harness);
    let op_cleared = camcraft_app::model::find_by_name(&harness.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&harness.state().state.world, &e))
        .expect("live op after clear");
    assert_eq!(op_cleared.spindle_rpm, None);
}

/// Apply of the operation page (flow slice 19: the speed is an edit of it).
fn apply(h: &mut Harness<'static, ShellUi>) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Apply").click();
    h.run_steps(3);
}

#[test]
fn operation_spindle_speed_left_untouched_sends_no_command() {
    for override_rpm in [None, Some(4800.0)] {
        for as_vc in [false, true] {
            let mut h = shell_harness();
            h.run();
            let op_name = h.state().state.op_ui.name.clone();
            if let Some(r) = override_rpm {
                let s = &mut h.state_mut().state;
                let cmd = camcraft_app::commands::EditOperationParams::with_spindle_rpm(
                    &s.world,
                    &op_name,
                    Some(r),
                )
                .expect("seed override");
                s.history.execute(&s.world, cmd);
            }
            h.state_mut().state.spindle_as_vc = as_vc;
            h.get_by_label("Tool group").click();
            h.run_steps(3);

            for key in [Some(egui::Key::Enter), Some(egui::Key::Tab), Some(egui::Key::Escape), None] {
                let before_len = h.state().state.history.done_len();
                let n = h.get_by_label("Operation spindle speed");
                n.scroll_to_me();
                h.run_steps(2);
                let n = h.get_by_label("Operation spindle speed");
                n.focus();
                h.run();
                if let Some(k) = key {
                    h.key_press(k);
                } else {
                    h.get_by_label("Spindle speed").focus();
                }
                h.run_steps(3);
                assert_eq!(h.state().state.history.done_len(), before_len, "no command queued for {override_rpm:?} vc={as_vc} key={key:?}");
                let cur = camcraft_app::model::find_by_name(&h.state().state.world, &op_name)
                    .and_then(|e| camcraft_app::model::operation_of(&h.state().state.world, &e))
                    .expect("op");
                assert_eq!(cur.spindle_rpm.map(f64::to_bits), override_rpm.map(f64::to_bits));
            }
        }
    }
}

#[test]
fn clamped_operation_spindle_speed_keeps_note_and_skips_noop_undo() {
    let mut h = shell_harness();
    h.run();
    let op_name = h.state().state.op_ui.name.clone();
    let machine = camcraft_app::machine::Machine {
        model: "ClampMill".into(),
        vendor: "Test".into(),
        spindle_min: Some(500.0),
        spindle_max: Some(6000.0),
        ..Default::default()
    };
    {
        let s = &mut h.state_mut().state;
        let cmd = camcraft_app::commands::LoadMachine::new(&s.world, "clamp.mch".into(), Some(machine)).expect("machine");
        s.history.execute(&s.world, cmd);
    }
    h.get_by_label("Tool group").click();
    h.run_steps(3);

    let done_before = h.state().state.history.done_len();
    let field = h.get_by_label("Operation spindle speed");
    field.focus();
    field.type_text("9000");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(
        h.state().state.status.contains("held to the machine's maximum 6000"),
        "the clamp note is said at the edit: {}",
        h.state().state.status
    );
    apply(&mut h);
    assert_eq!(h.state().state.history.done_len(), done_before + 1, "one command for the edit");
    let status = h.state().state.status.to_string();
    assert!(status.contains("1 edit applied") && status.contains("held to the machine's maximum 6000"), "the note stays with the apply: {status}");
    let op = camcraft_app::model::find_by_name(&h.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&h.state().state.world, &e))
        .expect("op");
    assert_eq!(op.spindle_rpm, Some(6000.0));

    // Re-entering another over-max value that clamps to the already-held 6000
    // queues no no-op undo entry and keeps the clamp note.
    let done_after_clamp = h.state().state.history.done_len();
    let field2 = h.get_by_label("Operation spindle speed");
    field2.focus();
    field2.type_text("9500");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().state.history.done_len(), done_after_clamp, "no-op clamp skips history entry");
    assert!(
        h.state().state.status.contains("held to the machine's maximum 6000"),
        "clamp note stays on no-op clamp: {}",
        h.state().state.status
    );
}

#[test]
fn the_feeds_tab_shows_surface_speed_and_chip_load_for_operation() {
    let mut harness = shell_harness();
    harness.run();
    harness.get_by_label("Tool group").click();
    harness.run();
    assert!(harness.query_by_label("Surface speed").is_some(), "Vc row is shown");
    assert!(
        harness.query_by_role_and_label(Role::SpinButton, "Feed per tooth (fz)").is_some(),
        "fz spin button is shown"
    );
    assert!(
        harness.query_by_role_and_label(Role::SpinButton, "Plunge fz").is_some(),
        "plunge fz spin button is shown"
    );
    // When flutes are missing, the fz field is disabled rather than dividing by zero.
    {
        let st = &mut harness.state_mut().state;
        let op = model::find_by_name(&st.world, "Contour1")
            .and_then(|e| model::operation_of(&st.world, &e))
            .expect("op");
        let tool = model::find_by_name(&st.world, &op.tool)
            .and_then(|t| model::tool_of(&st.world, &t))
            .expect("tool");
        let cmd = camcraft_app::commands::ChangeTool::new(
            &st.world,
            &op.tool,
            camcraft_app::tools::Tool { flutes: None, ..tool },
        )
        .expect("change tool");
        st.history.execute(&st.world, cmd);
    }
    harness.run();
    let fz_node = harness.get_by_role_and_label(Role::SpinButton, "Feed per tooth (fz)");
    assert!(fz_node.accesskit_node().is_disabled(), "fz must be disabled when flutes are not stated");
}

#[test]
fn operation_surface_speed_reads_the_operation_spindle_speed() {
    // #5172 with the chip-load rows: an operation that states its own
    // spindle speed shows Vc (and edits fz) at that speed, not the tool's.
    use crate::egui_app::tool_library_dialog::{recipes_derived, recipes_fill};
    let mut h = shell_harness();
    h.run();
    let op_name = h.state().state.op_ui.name.clone();
    let (d, tool_rpm) = {
        let w = &h.state().state.world;
        let op = model::find_by_name(w, &op_name).and_then(|e| model::operation_of(w, &e)).expect("op");
        let t = model::find_by_name(w, &op.tool).and_then(|e| model::tool_of(w, &e)).expect("tool");
        (t.diameter, t.rpm)
    };
    let override_rpm = (tool_rpm * 2.0).max(1000.0);
    {
        let s = &mut h.state_mut().state;
        let cmd = camcraft_app::commands::EditOperationParams::with_spindle_rpm(&s.world, &op_name, Some(override_rpm))
            .expect("seed override");
        s.history.execute(&s.world, cmd);
        s.doc_version += 1;
    }
    h.get_by_label("Tool group").click();
    h.run_steps(3);
    let u = h.state().state.units();
    let at_op = recipes_derived::vc_text(recipes_fill::surface_speed(d, override_rpm).expect("vc at op speed"), u);
    assert!(h.query_by_label(&at_op).is_some(), "Vc row reads the operation speed: {at_op}");
    if let Some(vc_tool) = recipes_fill::surface_speed(d, tool_rpm) {
        let at_tool = recipes_derived::vc_text(vc_tool, u);
        assert!(at_tool == at_op || h.query_by_label(&at_tool).is_none(), "Vc row must not read the tool speed: {at_tool}");
    }
}

/// #7569 SF1: the tool row's held-speed note shows without a history
/// entry when the edit lands on the tool's current speed: re-entering an
/// over-max value that holds to the speed the tool already runs adds no
/// undo entry, and the note stays in the status line.
#[test]
fn clamped_tool_spindle_speed_keeps_note_and_skips_noop_undo() {
    let mut h = shell_harness();
    h.run();
    let op_name = h.state().state.op_ui.name.clone();
    {
        let s = &mut h.state_mut().state;
        // The operation states its own speed: the tool edit serves the
        // other operations, and this one is not in the way.
        let cmd = camcraft_app::commands::EditOperationParams::with_spindle_rpm(&s.world, &op_name, Some(4800.0))
            .expect("seed override");
        s.history.execute(&s.world, cmd);
        let machine = camcraft_app::machine::Machine {
            model: "ClampMill".into(),
            vendor: "Test".into(),
            spindle_min: Some(500.0),
            spindle_max: Some(6000.0),
            ..Default::default()
        };
        let cmd = camcraft_app::commands::LoadMachine::new(&s.world, "clamp.mch".into(), Some(machine)).expect("machine");
        s.history.execute(&s.world, cmd);
    }
    h.get_by_label("Tool group").click();
    h.run_steps(3);

    let done_before = h.state().state.history.done_len();
    let field = h.get_by_label("Spindle speed");
    field.focus();
    field.type_text("9000");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);

    assert_eq!(h.state().state.history.done_len(), done_before + 1, "one ChangeTool command");
    assert!(
        h.state().state.status.contains("held to the machine's maximum 6000"),
        "the hold note must stay in status after the command drains: {}",
        h.state().state.status
    );
    let tool_name = camcraft_app::model::find_by_name(&h.state().state.world, &op_name)
        .and_then(|e| camcraft_app::model::operation_of(&h.state().state.world, &e))
        .expect("op")
        .tool;
    let tool_rpm = camcraft_app::model::find_by_name(&h.state().state.world, &tool_name)
        .and_then(|e| camcraft_app::model::tool_of(&h.state().state.world, &e))
        .expect("tool")
        .rpm;
    assert_eq!(tool_rpm, 6000.0, "the tool row stores the held speed");

    // Re-entering another over-max value that lands on the held 6000: the
    // tool does not change, so no undo entry is added and the note stays.
    let done_after_clamp = h.state().state.history.done_len();
    let field2 = h.get_by_label("Spindle speed");
    field2.focus();
    field2.type_text("9500");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().state.history.done_len(), done_after_clamp, "an unchanged tool edit adds no history entry");
    assert!(
        h.state().state.status.contains("held to the machine's maximum 6000"),
        "the note stays on the unchanged edit: {}",
        h.state().state.status
    );
}
