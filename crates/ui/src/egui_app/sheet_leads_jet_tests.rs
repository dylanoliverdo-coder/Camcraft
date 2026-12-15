//! #5107 part 3: the sheet lead plan (#4586) on the Lead in / Lead out
//! tab of the Waterjet and Laser Profile pages - the same rows as the
//! plasma page's (`sheet_leads_page`). Each page shows the rows, a plan
//! set through the page applies in one undoable step, an override added
//! on the page reaches the op's parameters, and showing a set plan does
//! not change the draft. The edge-start hint says that these posts still
//! dwell at a start off the plate.
//! Provenance: our own tests over our own pages.

use camcraft_app::commands::{AddTool, CreateOperation, LoadMachine};
use camcraft_app::machine;
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpType, SrcRef};
use camcraft_app::plasma::{ContourLead, LeadPlan, LeadStyle};
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

use super::dialog_tests::page;
use crate::state::{CommandKind, State, UiTarget};

const KINDS: [OpType; 2] = [OpType::WaterjetProfile, OpType::LaserProfile];

fn leads_of(p: &OpParams) -> &LeadPlan {
    match p {
        OpParams::WaterjetProfile(p) => &p.leads,
        OpParams::LaserProfile(p) => &p.leads,
        other => panic!("a waterjet or laser op expected, got {other:?}"),
    }
}

fn leads_mut(p: &mut OpParams) -> &mut LeadPlan {
    match p {
        OpParams::WaterjetProfile(p) => &mut p.leads,
        OpParams::LaserProfile(p) => &mut p.leads,
        other => panic!("a waterjet or laser op expected, got {other:?}"),
    }
}

/// A `kind` op named "Op" (its own tool, default parameters but `leads`),
/// opened on the Lead in / Lead out tab of the operation page.
fn opened(kind: OpType, leads: LeadPlan) -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 6.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    if kind == OpType::LaserProfile {
        state.pending.push_back(CommandKind::LoadBuiltinMachine("Grbl laser cutter (template)".into()));
    }
    state.drain_actions();
    if kind == OpType::WaterjetProfile {
        // No waterjet ships built in: mount the blank waterjet draft.
        let text = machine::draft::MachineDraft::blank(machine::Kind::Waterjet).text();
        let jet = machine::parse_mch(&text).expect("the blank waterjet parses");
        state.history.execute(&state.world, LoadMachine::new(&state.world, "waterjet.mch".into(), Some(jet)).expect("mount"));
    }
    let tool = match kind {
        OpType::LaserProfile => camcraft_app::laser_tools::laser_tool(0.2),
        _ => camcraft_app::waterjet_tools::waterjet_tool(0.8),
    };
    state.history.execute(&state.world, AddTool::new(&state.world, "T", tool).expect("tool"));
    let mut params = crate::operations::quick_params(kind.ordinal());
    *leads_mut(&mut params) = leads;
    state.history.execute(&state.world, CreateOperation::new(&state.world, "Op", "T", SrcRef::Stock, params).expect("operation"));
    state.pending.push_back(CommandKind::Select(Some("Op".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("Op".into());
    state.sync_ops_ui();
    state.op_tab = super::op_tabs::SEC_LEADS;
    state
}

fn live(state: &State) -> LeadPlan {
    let op = model::find_by_name(&state.world, "Op").and_then(|e| model::operation_of(&state.world, &e)).expect("Op");
    leads_of(&op.params).clone()
}

fn draft(state: &State) -> LeadPlan {
    leads_of(&state.op_ui.params).clone()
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
fn each_jet_and_beam_page_shows_the_lead_plan_rows() {
    for kind in KINDS {
        let mut h = page(opened(kind, LeadPlan::default()));
        h.run();
        for label in ["Lead-in style", "Lead-out style", "Corner start", "Edge start", "Add lead override", "Add to cut sequence"] {
            assert!(h.query_by_label(label).is_some(), "{kind:?}: Lead in / Lead out has {label:?}");
        }
        assert!(h.query_by_label("Lead shape").is_some(), "{kind:?}: the old lead shape row stays");
    }
}

#[test]
fn the_edge_start_hint_says_the_post_still_dwells_off_the_plate() {
    // The hint is the hover text of the Edge start row.
    for (kind, valve) in [(OpType::WaterjetProfile, true), (OpType::LaserProfile, false)] {
        let mut h = page(opened(kind, LeadPlan::default()));
        h.run();
        h.get_by_role_and_label(Role::Label, "Edge start").hover();
        h.run_steps(30);
        assert!(h.query_by_label_contains("an edge start leads each outer contour in").is_some(), "{kind:?}: the edge start hint shows");
        assert!(h.query_by_label_contains("the post still writes its pierce dwell").is_some(), "{kind:?}: the hint says the post dwells");
        assert_eq!(h.query_by_label_contains("valve and abrasive start").is_some(), valve, "{kind:?}: only the jet starts the abrasive");
        assert!(h.query_by_label_contains("with no pierce (").is_none(), "{kind:?}: no bare 'no pierce'");
    }
}

#[test]
fn styles_and_starts_set_through_each_page_apply_and_one_undo_restores_the_plan() {
    for kind in KINDS {
        let mut h = page(opened(kind, LeadPlan::default()));
        h.run();
        choose(&mut h, "Lead-in style", "Tangent");
        choose(&mut h, "Lead-out style", "Angled");
        press(&mut h, "Corner start");
        press(&mut h, "Edge start");
        assert_eq!(live(h.state()), LeadPlan::default(), "{kind:?}: the world waits for Apply");
        apply(&mut h);
        let want = LeadPlan {
            style_in: LeadStyle::Tangent,
            style_out: LeadStyle::Angled(45.0),
            corner_start: true,
            edge_start: true,
            ..LeadPlan::default()
        };
        assert_eq!(live(h.state()), want, "{kind:?}: Apply committed the plan: {}", h.state().status);
        undo(&mut h);
        assert_eq!(live(h.state()), LeadPlan::default(), "{kind:?}: one undo restores the plan");
    }
}

#[test]
fn an_override_added_on_each_page_reaches_the_ops_parameters() {
    for kind in KINDS {
        let mut h = page(opened(kind, LeadPlan::default()));
        h.run();
        press(&mut h, "Add lead override");
        choose(&mut h, "Override 1 lead-in style", "Perpendicular");
        choose(&mut h, "Override 1 corner start", "On");
        apply(&mut h);
        let want = vec![ContourLead { contour: 1, style_in: Some(LeadStyle::Perpendicular), corner_start: Some(true), ..ContourLead::default() }];
        assert_eq!(live(h.state()).contours, want, "{kind:?}: Apply committed the override: {}", h.state().status);
        undo(&mut h);
        assert!(live(h.state()).contours.is_empty(), "{kind:?}: one undo removes the override");
    }
}

#[test]
fn a_set_plan_shows_on_each_page_without_changing_the_draft() {
    let set = LeadPlan {
        style_in: LeadStyle::Angled(30.0),
        style_out: LeadStyle::Perpendicular,
        corner_start: true,
        edge_start: true,
        contours: vec![ContourLead {
            contour: 5,
            style_in: Some(LeadStyle::Angled(120.0)),
            style_out: None,
            lead_in: Some(2.25),
            lead_out: None,
            corner_start: Some(false),
        }],
        order: vec![3, 5, 1],
    };
    for kind in KINDS {
        let mut h = page(opened(kind, set.clone()));
        h.run_steps(5);
        for label in ["Lead-in angle", "Override 1 lead-in angle", "Override 1 contour", "Cut 3"] {
            assert!(h.query_by_label(label).is_some(), "{kind:?}: the set plan shows {label:?}");
        }
        assert_eq!(draft(h.state()), set, "{kind:?}: showing the plan does not change the draft");
    }
}
