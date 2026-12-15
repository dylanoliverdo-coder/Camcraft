//! #5107: the lead plan of the Plasma Profile (#4586) on its Lead in /
//! Lead out tab - the lead styles and the angle of an angled lead, the
//! corner start, the edge start, the lead overrides and the manual cut
//! sequence. The rows edit the page draft, and Apply rides
//! `EditOperationParams`: a plan set through the page undoes in one step.
//! Showing a set plan does not change the draft, and a value out of
//! range is taken as typed and refused by name at Apply (the command
//! door's `LeadPlan::door`), never clamped by the page.
//! Provenance: our own tests over our own page.

use camcraft_app::commands::{AddTool, CreateOperation};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpType, SrcRef};
use camcraft_app::plasma::{ContourLead, LeadPlan, LeadStyle};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

use super::dialog_tests::page;
use crate::state::{CommandKind, State, UiTarget};

/// A plasma op named "Op" (a torch tool, default parameters but `leads`),
/// opened on the Lead in / Lead out tab of the operation page.
fn opened(leads: LeadPlan) -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 6.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.pending.push_back(CommandKind::LoadBuiltinMachine("Tormach 1300PL".into()));
    state.drain_actions();
    let tool = camcraft_app::tools::torch_tool(1.5);
    state.history.execute(&state.world, AddTool::new(&state.world, "PT-KERF-150", tool).expect("tool"));
    let mut params = crate::operations::quick_params(OpType::PlasmaProfile.ordinal());
    let OpParams::PlasmaProfile(p) = &mut params else { panic!("plasma quick params") };
    p.leads = leads;
    state.history.execute(
        &state.world,
        CreateOperation::new(&state.world, "Op", "PT-KERF-150", SrcRef::Stock, params).expect("operation"),
    );
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    state.op_tab = super::op_tabs::SEC_LEADS;
    state
}

fn live(state: &State) -> LeadPlan {
    match model::find_by_name(&state.world, "Op").and_then(|e| model::operation_of(&state.world, &e)).map(|o| o.params) {
        Some(OpParams::PlasmaProfile(p)) => p.leads,
        other => panic!("a plasma op expected, got {other:?}"),
    }
}

fn draft(state: &State) -> LeadPlan {
    match &state.op_ui.params {
        OpParams::PlasmaProfile(p) => p.leads.clone(),
        other => panic!("a plasma draft expected, got {other:?}"),
    }
}

fn press(h: &mut Harness<'static, State>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(3);
}

/// Open the combo on `row` and pick `choice`.
fn choose(h: &mut Harness<'static, State>, row: &str, choice: &str) {
    h.get_by_role_and_label(Role::Label, row).scroll_to_me();
    h.run_steps(3);
    let r = h.get_by_role_and_label(Role::Label, row).rect();
    h.query_all_by_role(Role::ComboBox)
        .find(|n| (n.rect().center().y - r.center().y).abs() < 12.0)
        .unwrap_or_else(|| panic!("a combo on {row:?}"))
        .click();
    h.run_steps(3);
    press(h, choice);
}

fn apply(h: &mut Harness<'static, State>) {
    press(h, "Apply");
    h.state_mut().drain_actions();
}

fn undo(h: &mut Harness<'static, State>) {
    let st = h.state_mut();
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
}

#[test]
fn the_leads_tab_shows_the_plan_rows_and_an_angle_only_for_an_angled_lead() {
    let mut h = page(opened(LeadPlan::default()));
    h.run();
    for label in ["Lead-in style", "Lead-out style", "Corner start", "Edge start", "Add lead override", "Add to cut sequence"] {
        assert!(h.query_by_label(label).is_some(), "Lead in / Lead out has {label:?}");
    }
    assert!(h.query_by_label("Lead-in angle").is_none(), "no angle row for an arc lead");
    choose(&mut h, "Lead-in style", "Angled");
    assert!(h.query_by_label("Lead-in angle").is_some(), "an angled lead-in shows its angle");
    assert_eq!(draft(h.state()).style_in, LeadStyle::Angled(45.0));
    choose(&mut h, "Lead-out style", "Tangent");
    assert_eq!(draft(h.state()).style_out, LeadStyle::Tangent);
    assert!(h.query_by_label("Lead-out angle").is_none(), "a tangent lead has no angle");
}

#[test]
fn styles_and_starts_set_through_the_page_apply_and_one_undo_restores_the_plan() {
    let mut h = page(opened(LeadPlan::default()));
    h.run();
    choose(&mut h, "Lead-in style", "Perpendicular");
    choose(&mut h, "Lead-out style", "Angled");
    press(&mut h, "Corner start");
    press(&mut h, "Edge start");
    assert_eq!(live(h.state()), LeadPlan::default(), "the world waits for Apply");
    apply(&mut h);
    let want = LeadPlan {
        style_in: LeadStyle::Perpendicular,
        style_out: LeadStyle::Angled(45.0),
        corner_start: true,
        edge_start: true,
        ..LeadPlan::default()
    };
    assert_eq!(live(h.state()), want, "Apply committed the plan: {}", h.state().status);
    undo(&mut h);
    assert_eq!(live(h.state()), LeadPlan::default(), "one undo restores the plan");
}

#[test]
fn a_lead_override_is_added_set_applied_and_removed_by_the_page() {
    let mut h = page(opened(LeadPlan::default()));
    h.run();
    press(&mut h, "Add lead override");
    press(&mut h, "Remove override 1");
    assert!(h.query_by_label("Override 1 contour").is_none(), "the remove button drops the override");
    press(&mut h, "Add lead override");
    press(&mut h, "Add lead override");
    for label in ["Override 2 contour", "Override 2 lead-in style", "Override 2 lead-out style", "Override 2 lead-in length", "Override 2 lead-out length", "Override 2 corner start"] {
        assert!(h.query_by_label(label).is_some(), "the override shows {label:?}");
    }
    choose(&mut h, "Override 2 lead-in style", "Tangent");
    choose(&mut h, "Override 2 corner start", "Off");
    apply(&mut h);
    let want = vec![
        ContourLead { contour: 1, ..ContourLead::default() },
        ContourLead { contour: 2, style_in: Some(LeadStyle::Tangent), corner_start: Some(false), ..ContourLead::default() },
    ];
    assert_eq!(live(h.state()).contours, want, "Apply committed the overrides, each on its own contour: {}", h.state().status);
    undo(&mut h);
    assert!(live(h.state()).contours.is_empty(), "one undo removes the overrides");
}

#[test]
fn a_cut_sequence_is_built_applied_and_undone_by_the_page() {
    let mut h = page(opened(LeadPlan::default()));
    h.run();
    for _ in 0..3 {
        press(&mut h, "Add to cut sequence");
    }
    assert_eq!(draft(h.state()).order, vec![1, 2, 3], "each add names the first contour not yet in the sequence");
    press(&mut h, "Remove cut 1");
    press(&mut h, "Add to cut sequence");
    assert_eq!(draft(h.state()).order, vec![2, 3, 1], "a removed contour is the next one added");
    assert!(live(h.state()).order.is_empty(), "the world waits for Apply");
    apply(&mut h);
    assert_eq!(live(h.state()).order, vec![2, 3, 1], "Apply committed the sequence: {}", h.state().status);
    undo(&mut h);
    assert!(live(h.state()).order.is_empty(), "one undo clears the sequence");
}

#[test]
fn a_set_plan_shows_on_the_page_without_changing_the_draft() {
    // Every row of a set plan round-trips: the page writes a value back
    // only on an edit, so opening the tab never dirties the draft.
    let set = LeadPlan {
        style_in: LeadStyle::Angled(30.0),
        style_out: LeadStyle::Tangent,
        corner_start: true,
        edge_start: false,
        contours: vec![ContourLead {
            contour: 7,
            style_in: Some(LeadStyle::Angled(120.0)),
            style_out: Some(LeadStyle::Arc),
            lead_in: Some(4.25),
            lead_out: None,
            corner_start: Some(false),
        }],
        order: vec![4, 2, 7],
    };
    let mut h = page(opened(set.clone()));
    h.run_steps(5);
    for label in ["Lead-in angle", "Override 1 lead-in angle", "Cut 3"] {
        assert!(h.query_by_label(label).is_some(), "the set plan shows {label:?}");
    }
    assert_eq!(draft(h.state()), set, "showing the plan does not change the draft");
    // The override's lead-out is the operation's: the row says which length that is.
    assert!(
        h.query_all_by_label("3.0 mm").next().is_some(),
        "an override length left to the operation shows the operation's length"
    );
}

#[test]
fn an_angle_out_of_range_is_refused_by_name_at_apply_and_the_plan_stays() {
    let mut h = page(opened(LeadPlan::default()));
    h.run();
    choose(&mut h, "Lead-in style", "Angled");
    h.get_by_role_and_label(Role::SpinButton, "Lead-in angle").click();
    h.run();
    h.get_by_role_and_label(Role::SpinButton, "Lead-in angle").type_text("200");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run_steps(2);
    assert_eq!(draft(h.state()).style_in, LeadStyle::Angled(200.0), "the page takes the typed angle as it is");
    apply(&mut h);
    assert_eq!(live(h.state()), LeadPlan::default(), "the command door refused the plan");
    let status = &h.state().status;
    assert!(status.contains("angled lead-in must lie between 0 and 180 degrees"), "the refusal names the lead and the range: {status}");
}
