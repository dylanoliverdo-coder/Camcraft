//! Regressions for the New tool guide's copy and display behavior.
//! Gate map: covers ui::egui_app::guided_tool, ui::egui_app::tool_preview,
//! ui::egui_app::tool_turning_row, ui::state_guided_tool.

use super::*;
use camcraft_app::tools::{ToolKind, TurningData};
use camcraft_app::units::Unit;
use egui::accesskit::{Action, ActionData, ActionRequest};

const TURNING_SOURCE: &str = "Guided turning source";
const TURNING_COPY: &str = "Guided turning copy";
pub(in crate::egui_app::tests) const TURNING: TurningData = TurningData {
    vc: 1900.0,
    feed_per_rev: 0.0009,
    max_rpm: Some(90_000.5),
};

#[test]
fn guided_modal_title_uses_the_theme_text_ink_without_taking_step_focus() {
    const TITLE: &str = "Guided setup: New tool";
    fn title_has_ink(shape: &egui::Shape, ink: egui::Color32) -> bool {
        match shape {
            egui::Shape::Text(text) if text.galley.text() == TITLE => text
                .galley
                .job
                .sections
                .iter()
                .all(|section| section.format.color == ink),
            egui::Shape::Vec(shapes) => shapes.iter().any(|shape| title_has_ink(shape, ink)),
            _ => false,
        }
    }

    let _lock = snapshot_guard();
    let mut h = open();
    let focused_step = "Step 1 of 4: Starting point";
    for (theme_ref, ink) in [
        (ThemeRef::Dark, theme::Tokens::DARK.text),
        (ThemeRef::Named("light".into()), theme::Tokens::LIGHT.text),
    ] {
        theme_set(&mut h.state_mut().state.session_prefs, &theme_ref);
        h.run_steps(3);
        assert!(
            h.output()
                .shapes
                .iter()
                .any(|shape| title_has_ink(&shape.shape, ink))
        );
        assert!(h.get_by_label(focused_step).is_focused());
    }
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Dark);
    h.run();
}

pub(in crate::egui_app::tests) fn turning_review() -> H {
    let mut h = open();
    let mut tool = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(name, _)| *name == "TN-1600-0R8")
        .expect("catalog insert")
        .1;
    tool.turning = Some(TURNING);
    let state = &mut h.state_mut().state;
    state.pending.push_back(CommandKind::SetUnits(Unit::Inches));
    state.pending.push_back(CommandKind::AddTool {
        name: TURNING_SOURCE.into(),
        tool,
    });
    h.run_steps(3);
    source(
        &mut h,
        "Copy a document tool",
        "Document tool",
        TURNING_SOURCE,
    );
    draft(&mut h).draft.name = TURNING_COPY.into();
    click(&mut h, "Next");
    click(&mut h, "Next");
    h.get_by_role_and_label(Role::CheckBox, "Edit cutting data (optional)")
        .click_accesskit();
    h.run_steps(3);
    assert!(
        h.query_by_role_and_label(Role::SpinButton, "Surface speed")
            .is_some()
    );
    h
}

fn turning_of(h: &H, name: &str) -> TurningData {
    let state = &h.state().state;
    let entity = model::find_by_name(&state.world, name).expect("document tool");
    model::tool_of(&state.world, &entity)
        .and_then(|tool| tool.turning)
        .expect("stored turning data")
}

#[test]
fn guided_turning_copy_does_not_write_back_untouched_imperial_fields() {
    let mut h = turning_review();
    let done = h.state().state.history.done_len();
    assert_eq!(draft(&mut h).draft.turning, Some(TURNING));
    h.run_steps(4);
    assert_eq!(draft(&mut h).draft.turning, Some(TURNING));
    click(&mut h, "Finish");
    assert_eq!(turning_of(&h, TURNING_COPY), TURNING);
    assert_eq!(turning_of(&h, TURNING_SOURCE), TURNING);
    assert_eq!(h.state().state.history.done_len(), done + 1);
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, TURNING_COPY).is_none());
    assert_eq!(turning_of(&h, TURNING_SOURCE), TURNING);
}

#[test]
fn guided_turning_copy_lands_an_imperial_edit_above_the_old_display_cap() {
    let mut h = turning_review();
    let speed = h.get_by_role_and_label(Role::SpinButton, "Surface speed");
    let (target_node, target_tree) = speed.accesskit_node().locate();
    // 1950 m/min is valid, but is over the old 6000 ft/min display cap.
    h.event(egui::Event::AccessKitActionRequest(ActionRequest {
        action: Action::SetValue,
        target_node,
        target_tree,
        data: Some(ActionData::NumericValue(1950.0 / 0.3048)),
    }));
    h.run_steps(3);
    click(&mut h, "Finish");
    let landed = turning_of(&h, TURNING_COPY);
    assert!((landed.vc - 1950.0).abs() < 1e-9);
    assert_eq!(landed.feed_per_rev, TURNING.feed_per_rev);
    assert_eq!(landed.max_rpm, TURNING.max_rpm);
    assert_eq!(turning_of(&h, TURNING_SOURCE), TURNING);
}

fn change_units_and_wcs(h: &mut H) {
    for command in [
        CommandKind::SetUnits(Unit::Inches),
        CommandKind::SetWcs {
            pos: [0.0, 0.0, 1.0],
            roll_deg: 0.0,
            pitch_deg: 0.0,
            yaw_deg: 0.0,
        },
    ] {
        let before = draft(h).display.builds;
        let state = &mut h.state_mut().state;
        let revision = state.doc_version;
        state.pending.push_back(command);
        h.run_steps(3);
        assert!(h.state().state.doc_version > revision);
        assert_eq!(draft(h).display.builds, before);
    }
}

#[test]
fn guided_pickers_and_source_refusal_follow_selected_tool_inputs() {
    let mut h = open();
    h.get_by_role_and_label(Role::RadioButton, "Copy a document tool")
        .click();
    h.run_steps(3);
    pick(&mut h, "Document tool", DOCUMENT_SOURCE);
    let before = draft(&mut h).display.builds;
    assert_eq!((before.sources, before.refusal), (1, 1));
    h.run_steps(4);
    assert_eq!(draft(&mut h).display.builds, before);
    change_units_and_wcs(&mut h);

    let state = &mut h.state_mut().state;
    let entity = model::find_by_name(&state.world, DOCUMENT_SOURCE).expect("source");
    let mut tool = model::tool_of(&state.world, &entity).expect("source definition");
    tool.rpm *= 0.9;
    state.pending.push_back(CommandKind::ChangeTool {
        name: DOCUMENT_SOURCE.into(),
        tool,
    });
    h.run_steps(3);
    let edited = draft(&mut h).display.builds;
    assert_eq!(edited.document_reads, before.document_reads + 1);
    assert_eq!(edited.sources, before.sources + 1);
    assert_eq!(edited.refusal, before.refusal + 1);
    assert!(
        h.query_all_by_label_contains("Select the source again")
            .next()
            .is_some()
    );
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    let restored = draft(&mut h).display.builds;
    assert_eq!(restored.sources, edited.sources + 1);
    assert_eq!(restored.refusal, edited.refusal + 1);

    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::SetToolHolder {
            name: DOCUMENT_SOURCE.into(),
            entry: "BT30 ER20".into(),
            gauge: None,
            projection: None,
        });
    h.run_steps(3);
    let after = draft(&mut h).display.builds;
    assert_eq!(after.document_reads, restored.document_reads);
    assert_eq!(after.sources, restored.sources);
    assert_eq!(after.refusal, restored.refusal + 1);
    assert!(
        h.get_by_role_and_label(Role::Button, "Next")
            .accesskit_node()
            .is_disabled()
    );
    assert!(
        h.query_all_by_label_contains("library holder with stored placement")
            .next()
            .is_some()
    );
    h.run_steps(4);
    assert_eq!(
        draft(&mut h).display.builds,
        after,
        "the refused body is not read or cloned again"
    );
}

#[test]
fn guided_document_source_refusal_follows_machine_unmount_and_source_deletion() {
    const NOZZLE: &str = "Guided nozzle";
    let mut h = open();
    h.state_mut().state.pending.push_back(CommandKind::AddTool {
        name: NOZZLE.into(),
        tool: camcraft_app::waterjet_tools::waterjet_tool(0.8),
    });
    h.get_by_role_and_label(Role::RadioButton, "Copy a document tool")
        .click();
    h.run_steps(3);
    let before = draft(&mut h).display.builds;

    let fixture = machine::draft::MachineDraft::blank(machine::Kind::Waterjet);
    let mounted = machine::parse_mch(&fixture.value().to_string()).expect("waterjet parses");
    h.state_mut().state.pending.push_back(CommandKind::EditMachineApply {
        path: "guided-waterjet.mch".into(),
        machine: Box::new(mounted),
    });
    h.run_steps(3);
    let after_mount = draft(&mut h).display.builds;
    assert_eq!(after_mount.mount_reads, before.mount_reads + 1);
    assert_eq!(after_mount.sources, before.sources + 1);
    assert_eq!(after_mount.document_reads, before.document_reads);
    pick(&mut h, "Document tool", NOZZLE);
    let picked = draft(&mut h).display.builds;
    assert!(
        !h.get_by_role_and_label(Role::Button, "Next")
            .accesskit_node()
            .is_disabled()
    );

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    let after_unmount = draft(&mut h).display.builds;
    assert_eq!(after_unmount.sources, picked.sources + 1);
    assert_eq!(after_unmount.refusal, picked.refusal + 1);
    assert!(
        h.query_all_by_label_contains("Select the source again")
            .next()
            .is_some()
    );

    h.state_mut().state.pending.push_back(CommandKind::DeleteTool(NOZZLE.into()));
    h.run_steps(3);
    let deleted = draft(&mut h).display.builds;
    assert_eq!(deleted.sources, after_unmount.sources + 1);
    assert_eq!(deleted.refusal, after_unmount.refusal + 1);
    assert!(
        h.query_all_by_label_contains("source tool is no longer in the document")
            .next()
            .is_some()
    );
}

pub(super) fn pick_type(h: &mut H, name: &str, expected: ToolKind) {
    h.run_steps(4);
    assert!(h.query_by_role_and_label(Role::Button, name).is_none());
    // A named action targets the combo itself while the modal is settling.
    h.get_by_role_and_label(Role::ComboBox, "Type")
        .click_accesskit();
    h.run_steps(3);
    h.query_by_role_and_label(Role::Button, name)
        .expect("the Type popup opens and shows the named option")
        .click_accesskit();
    h.run_steps(3);
    assert_eq!(draft(h).draft.tool_kind(), expected);
    // An accessible option click need not count as a pointer click for
    // egui's menu-close rule.
    if h.query_by_role_and_label(Role::Button, name).is_some() {
        h.key_press(egui::Key::Escape);
        h.run_steps(3);
        assert!(h.query_by_role_and_label(Role::Button, name).is_none());
    }
}

#[test]
fn guided_cutter_preview_and_holder_picker_reuse_still_frames_and_follow_edits() {
    let mut h = open();
    click(&mut h, "Next");
    pick_type(&mut h, "Thread mill", ToolKind::ThreadMill);
    let thread = draft(&mut h).display.builds;
    assert!(thread.cutter > 0 && thread.kinds > 0);
    h.run_steps(4);
    assert_eq!(draft(&mut h).display.builds, thread);
    draft(&mut h).draft.diameter += 0.5;
    h.run_steps(3);
    assert_eq!(draft(&mut h).display.builds.cutter, thread.cutter + 1);
    assert_eq!(draft(&mut h).display.builds.kinds, thread.kinds);
    change_units_and_wcs(&mut h);
    let before_mount = draft(&mut h).display.builds;
    h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine("Lathe".into()));
    h.run_steps(3);
    let mounted = draft(&mut h).display.builds;
    assert_eq!(mounted.kinds, before_mount.kinds + 1);
    assert_eq!(mounted.mount_reads, before_mount.mount_reads + 1);
    assert_eq!(mounted.cutter, before_mount.cutter);

    click(&mut h, "Next");
    let spun = draft(&mut h).display.builds;
    assert_eq!(spun.holders, 1);
    h.run_steps(4);
    assert_eq!(draft(&mut h).display.builds, spun);
    click(&mut h, "Back");
    pick_type(&mut h, "Turning insert", ToolKind::Turning);
    click(&mut h, "Next");
    assert_eq!(draft(&mut h).display.builds.holders, spun.holders + 1);
}

#[test]
fn guided_holder_clamp_reuses_the_fit_across_still_frames_steps_and_units() {
    fn shows(h: &H, label: &str) -> bool {
        h.query_all_by_label_contains(label).next().is_some()
    }

    let mut h = open();
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::SetUnits(Unit::Millimeters));
    source(
        &mut h,
        "Copy a document tool",
        "Document tool",
        DOCUMENT_SOURCE,
    );
    draft(&mut h).draft.shank_d = 6.0;
    click(&mut h, "Next");
    pick(&mut h, "Holder", "BT30 ER20");
    assert!(shows(&h, "Fits: the shank Ø6"));
    assert!(shows(&h, "1 to 13 mm (ER20 collets)"));
    assert_eq!(draft(&mut h).display.builds.clamp, 1);
    h.run_steps(4);
    assert_eq!(draft(&mut h).display.builds.clamp, 1);

    click(&mut h, "Next");
    h.run_steps(4);
    assert!(shows(&h, "Fits: the shank Ø6"));
    assert_eq!(draft(&mut h).display.builds.clamp, 1);
    h.state_mut()
        .state
        .pending
        .push_back(CommandKind::SetUnits(Unit::Inches));
    h.run_steps(3);
    assert!(shows(&h, "Fits: the shank Ø0.23622 is"));
    assert!(shows(&h, "in (ER20 collets)"));
    assert_eq!(draft(&mut h).display.builds.clamp, 1);

    draft(&mut h).draft.shank_d = 8.0;
    h.run_steps(3);
    assert!(shows(&h, "Fits: the shank Ø0.31496 is"));
    assert_eq!(draft(&mut h).display.builds.clamp, 2);
    draft(&mut h).holder = HolderPick::Named("BT30 ER16".into());
    h.run_steps(3);
    assert!(shows(&h, "in (ER16 collets)"));
    assert_eq!(draft(&mut h).display.builds.clamp, 3);

    draft(&mut h).draft.shank_d = 12.0;
    h.run_steps(3);
    assert!(!shows(&h, "Fits:"));
    assert!(shows(&h, "does not fit"));
    assert!(
        h.get_by_role_and_label(Role::Button, "Finish")
            .accesskit_node()
            .is_disabled()
    );
    assert_eq!(draft(&mut h).display.builds.clamp, 3);
}
