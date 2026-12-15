//! #4601: Contour -> Feeds -> Climb milling draws the SolidCraft kit
//! checkbox through the form seam; caption, box and Space edit the draft,
//! Apply writes the world with one undo entry, one Undo restores it.
//! Moved out of `tests.rs` (source-size budget) when #4601 extended it.
//! Provenance: our own shell harness test, ported from the M-c spike.

use super::*;

/// Port of the spike's `click_apply_edits_operation_through_commands`
/// (M-c: the properties pane is the real one now). The draft law end to
/// end: the checkbox edits the staged `op_ui` only, Apply queues
/// EditOperationParams, and the NEXT drain writes the world - the history
/// afterwards is the proof, not any intermediate queue state (egui may run
/// the state closure across several passes per `run`).
#[test]
fn click_apply_edits_operation_through_commands() {
    use egui::accesskit::{Role, Toggled};
    use egui_kittest::kittest::NodeT;

    let mut harness = shell_harness();
    let live_climb = |h: &Harness<'static, ShellUi>| {
        let st = &h.state().state;
        let entity = model::find_by_name(&st.world, "Contour1").expect("seeded Contour1");
        let op = model::operation_of(&st.world, &entity).expect("Contour1 operation");
        match op.params {
            OpParams::Contour { climb, .. } => climb,
            _ => panic!("Contour1 must be a Contour operation"),
        }
    };
    let staged_climb = |h: &Harness<'static, ShellUi>| match h.state().state.op_ui.params {
        OpParams::Contour { climb, .. } => climb,
        _ => panic!("Contour1 must have a Contour draft"),
    };
    assert!(staged_climb(&harness));
    assert!(live_climb(&harness));
    // #5502: the checkbox lives in the Contour's Geometry group, which is
    // open on first show.
    assert!(harness.state().state.section_shown(crate::egui_app::op_tabs::SEC_GEO));
    let history_before = harness.state().state.history.done_len();
    let checkbox = harness.get_by_role_and_label(Role::CheckBox, "Climb milling");
    assert!(!checkbox.accesskit_node().is_disabled());
    assert_eq!(checkbox.accesskit_node().toggled(), Some(Toggled::True));

    // Keep this caption-click pin explicit now that the checkbox has the same accessible name.
    harness.get_by_role_and_label(Role::Label, "Climb milling").scroll_to_me();
    harness.run();
    harness.get_by_role_and_label(Role::Label, "Climb milling").click();
    harness.run();
    assert!(!staged_climb(&harness), "caption click did not change the draft");

    // Node::click sends a pointer event at the box's live bounds.
    harness.get_by_role_and_label(Role::CheckBox, "Climb milling").scroll_to_me();
    harness.run();
    harness.get_by_role_and_label(Role::CheckBox, "Climb milling").click();
    harness.run();
    assert!(staged_climb(&harness), "box click did not change the draft");

    harness.get_by_role_and_label(Role::CheckBox, "Climb milling").focus();
    harness.run();
    assert!(harness.get_by_role_and_label(Role::CheckBox, "Climb milling").is_focused());
    harness.key_press(Key::Space);
    harness.run();
    assert!(!staged_climb(&harness), "Space did not change the draft");
    assert_eq!(
        harness.get_by_role_and_label(Role::CheckBox, "Climb milling").accesskit_node().toggled(),
        Some(Toggled::False)
    );
    assert!(live_climb(&harness), "activation must leave the world unchanged until Apply");
    assert_eq!(harness.state().state.history.done_len(), history_before);

    harness.get_by_label("Apply").scroll_to_me();
    harness.run();
    harness.get_by_label("Apply").click();
    harness.run();
    assert!(!live_climb(&harness), "Apply did not reach the world");
    let st = &harness.state().state;
    assert_eq!(st.history.done_len(), history_before + 1, "Apply must add one undo entry");
    assert!(
        !st.pending
            .iter()
            .any(|c| matches!(c, CommandKind::EditOperationParams { .. })),
        "the queued command outlived the drain - queue and panels disagree"
    );
    assert!(
        !st.history.can_redo() && st.history.can_undo(),
        "Apply must sit on the undo timeline"
    );
    harness.state_mut().state.pending.push_back(CommandKind::Undo);
    harness.run();
    assert!(live_climb(&harness), "one Undo must restore the original Climb milling value");
    assert_eq!(harness.state().state.history.done_len(), history_before);
}
