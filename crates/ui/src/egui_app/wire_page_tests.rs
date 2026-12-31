//! #1148: wire skim and tab controls edit the draft, then Apply and undo.
//! Provenance: our own UI contract over synthetic wire conditions.
//! Gate map (M4.4): covers ui::egui_app::wire_page.

use egui::accesskit::Role;
use crate::egui_app::test_harness::Harness;
use egui_kittest::kittest::{Queryable, NodeT};
use camcraft_app::{model, operation::{OpParams, WireContourOp}};
use crate::state::{CommandKind, State};
use super::super::dialog_tests::page;

pub(in crate::egui_app) fn wire_page() -> Harness<'static, State> {
    let mut st = super::super::dialog_tests::opened(super::super::dialog_tests::face());
    let machine = camcraft_app::machine::parse_mch(include_str!("../../../app/tests/edm/wire-iso-fixture.mch")).expect("fixture");
    st.pending.push_back(CommandKind::EditMachineApply { path: "wire-test.mch".into(), machine: Box::new(machine) });
    st.pending.push_back(CommandKind::AddTool {
        name: "EDM-W025".into(),
        tool: camcraft_app::wire_tools::wire_tool(0.25),
    });
    st.drain_actions();
    let kind = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Wire Contour").expect("wire kind");
    crate::actions::add_operation(&mut st, kind);
    st.drain_actions();
    st.sync_ops_ui();
    st.op_tab = super::super::op_tabs::SEC_PASSES;
    let mut h = page(st);
    h.run();
    assert_eq!(live(&h).condition, "C110", "the fixture starts with a live rough pass");
    h
}

pub(in crate::egui_app) fn draft<'a>(h: &'a Harness<'static, State>) -> &'a WireContourOp {
    let OpParams::WireContour(w) = &h.state().op_ui.params else { panic!("wire draft") };
    w
}

fn live(h: &Harness<'static, State>) -> WireContourOp {
    let st = h.state();
    let name = st.selected_operation().unwrap_or_else(|| panic!("selected operation: {}", st.status));
    let op = model::find_by_name(&st.world, &name).and_then(|e| model::operation_of(&st.world, &e)).expect("operation");
    let OpParams::WireContour(w) = op.params else { panic!("wire operation") };
    w
}

fn press(h: &mut Harness<'static, State>, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(3);
}

/// Scroll a row's label into view. A click on the label would land on
/// the row's control, which carries the same name (#1119).
fn show_row(h: &mut Harness<'static, State>, row: &str) {
    h.get_by_role_and_label(Role::Label, row).scroll_to_me();
    h.run_steps(3);
}

fn choose(h: &mut Harness<'static, State>, row: &str, choice: &str) {
    let r = h.get_by_role_and_label(Role::Label, row).rect();
    h.query_all_by_role(Role::ComboBox)
        .find(|n| (n.rect().center().y - r.center().y).abs() < 12.0)
        .expect("condition combo on row").click();
    h.run_steps(3);
    press(h, choice);
}

#[test]
fn wire_skims_add_reorder_remove_and_apply_undo() {
    let mut h = wire_page();
    press(&mut h, "Add skim");
    choose(&mut h, "Skim 1 condition", "S21");
    press(&mut h, "Skim 1 reverse");
    press(&mut h, "Add skim");
    choose(&mut h, "Skim 2 condition", "S31");
    assert_eq!(draft(&h).skims.len(), 2);
    assert!(draft(&h).skims[0].reverse);
    press(&mut h, "Move skim 2 up");
    assert_eq!(draft(&h).skims[0].condition, "S31");
    press(&mut h, "Move skim 1 down");
    assert_eq!(draft(&h).skims[0].condition, "S21");
    press(&mut h, "Remove skim 2");
    assert_eq!(draft(&h).skims.len(), 1);
    assert!(live(&h).skims.is_empty(), "edits wait for Apply");
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    assert_eq!(live(&h).skims, draft(&h).skims);
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert!(live(&h).skims.is_empty(), "one undo restores the skim list");
}

#[test]
fn wire_tabs_and_capture_expose_all_stated_fields() {
    let mut h = wire_page();
    press(&mut h, "Freed piece captured");
    assert!(draft(&h).capture);
    press(&mut h, "Hold with tabs");
    press(&mut h, "Tab count stated");
    press(&mut h, "Tab width stated");
    for label in ["Tab count", "Tab width", "Tab cut-off condition"] {
        assert!(h.query_by_label(label).is_some(), "{label} is editable");
    }
    choose(&mut h, "Tab cut-off condition", "S21");
    press(&mut h, "Add tab position");
    for label in ["Tab 1 X", "Tab 1 Y", "Remove tab position 1"] {
        assert!(h.query_by_label(label).is_some(), "{label} is editable");
    }
    let tabs = draft(&h).tabs.as_ref().expect("tabs");
    assert!(tabs.count.is_some() && tabs.width.is_some());
    assert_eq!(tabs.cutoff_condition, "S21");
    assert_eq!(tabs.at.len(), 1);
    press(&mut h, "Remove tab position 1");
    assert!(draft(&h).tabs.as_ref().expect("tabs").at.is_empty());
    press(&mut h, "Hold with tabs");
    assert!(draft(&h).tabs.is_none());
}

#[test]
fn wire_skim_apply_shows_each_named_refusal() {
    for (ids, reason) in [
        (vec![""], "skim 1 of the Wire Contour names no EDM condition"),
        (vec!["S31", "S21"], "cut past the finished profile"),
        (vec!["S21", "C110", "S31"], "cut only air"),
        (vec!["W20"], "expects wire diameter 0.2 mm"),
    ] {
        let mut h = wire_page();
        for (i, id) in ids.iter().enumerate() {
            press(&mut h, "Add skim");
            if !id.is_empty() {
                choose(&mut h, &format!("Skim {} condition", i + 1), id);
            }
        }
        press(&mut h, "Apply");
        h.state_mut().drain_actions();
        h.run_steps(3);
        assert!(live(&h).skims.is_empty(), "a refused edit changes no live parameters");
        assert!(h.query_by_label_contains(reason).is_some(), "the page names {reason}: {}", h.state().status);
    }
}

#[test]
fn wire_skim_limits_and_order_controls_disable_invalid_actions() {
    let mut h = wire_page();
    if let OpParams::WireContour(w) = &mut h.state_mut().op_ui.params {
        w.skims = vec![camcraft_app::operation::WireSkim::default(); camcraft_app::operation::SKIMS_MAX];
    }
    h.run_steps(3);
    for label in ["Add skim", "Move skim 1 up", "Move skim 16 down"] {
        assert!(h.get_by_label(label).accesskit_node().is_disabled(), "{label} must be disabled");
    }
    assert!(!h.get_by_label("Move skim 1 down").accesskit_node().is_disabled());
    assert!(!h.get_by_label("Move skim 16 up").accesskit_node().is_disabled());
}

#[test]
fn wire_tab_position_limit_disables_add() {
    let mut h = wire_page();
    if let OpParams::WireContour(w) = &mut h.state_mut().op_ui.params {
        w.tabs = Some(camcraft_app::operation::WireTabs { at: vec![[0.0, 0.0]; 1024], ..Default::default() });
    }
    h.run_steps(3);
    assert!(h.get_by_label("Add tab position").accesskit_node().is_disabled());
    assert_eq!(draft(&h).tabs.as_ref().expect("tabs").at.len(), 1024);
}

#[test]
fn wire_unknown_condition_ids_stay_visible_and_unchanged() {
    let mut h = wire_page();
    if let OpParams::WireContour(w) = &mut h.state_mut().op_ui.params {
        w.condition = "missing rough".into();
        w.skims.push(camcraft_app::operation::WireSkim { condition: "missing skim".into(), reverse: false });
        w.tabs = Some(camcraft_app::operation::WireTabs { cutoff_condition: "missing cutoff".into(), ..Default::default() });
    }
    h.run_steps(3);
    for id in ["missing rough", "missing skim", "missing cutoff"] {
        assert!(h.query_all_by_role(Role::ComboBox).any(|n| n.value().as_deref() == Some(&format!("{id} (not stated by the machine)"))), "{id} remains visible");
    }
    assert_eq!(draft(&h).condition, "missing rough");
    assert_eq!(draft(&h).skims[0].condition, "missing skim");
    assert_eq!(draft(&h).tabs.as_ref().expect("tabs").cutoff_condition, "missing cutoff");
}

#[test]
fn wire_sync_pick_button_arms_and_says_the_next_click() {
    let mut h = wire_page();
    h.state_mut().op_tab = super::super::op_tabs::SEC_GEO;
    h.run_steps(3);
    press(&mut h, "4-axis (upper and lower profiles)");
    show_row(&mut h, "Pairing");
    choose(&mut h, "Pairing", "By sync points");
    assert!(h.query_by_label("Pick sync points in the viewport").is_some(), "the pick button shows");
    press(&mut h, "Pick sync points in the viewport");
    assert!(h.state().wire_sync.armed, "the button arms the pick");
    assert!(h.query_by_label("Stop picking sync points").is_some());
    assert!(h.query_by_label("Next: click the upper point of pair 1 (a vertex of the upper profile)").is_some());
    press(&mut h, "Stop picking sync points");
    assert!(!h.state().wire_sync.armed);
}

/// #1170: the 4-axis block states where the wire stands off and the
/// verify tolerance; a new block is the per-ruling choice and no
/// tolerance, and the choice edits the page draft.
#[test]
fn wire_four_axis_states_the_stand_off_choice_and_the_verify_tolerance() {
    use camcraft_app::operation::WireWidening;
    let mut h = wire_page();
    h.state_mut().op_tab = super::super::op_tabs::SEC_GEO;
    h.run_steps(3);
    press(&mut h, "4-axis (upper and lower profiles)");
    let four = draft(&h).four_axis.clone().expect("the block");
    assert_eq!((four.widening, four.verify_tolerance), (WireWidening::PerRuling, 0.0));
    assert!(h.query_by_label("Verify tolerance").is_some(), "the verify tolerance row shows");
    assert!(h.query_all_by_role(Role::ComboBox).any(|n| n.value().as_deref() == Some("Only where the surface twists")));
    show_row(&mut h, "Stand off");
    choose(&mut h, "Stand off", "The same all round");
    assert_eq!(draft(&h).four_axis.as_ref().expect("the block").widening, WireWidening::Uniform);
}

#[test]
fn the_open_cutoff_declarations_apply_and_undo_together() {
    let mut h = wire_page();
    let hold = "Both pieces clamped through all passes";
    let travel = "Stock centered in installed XY travel";
    assert!(h.query_by_label(hold).is_none());
    agie_post(&mut h);
    let OpParams::WireContour(op) = &mut h.state_mut().op_ui.params else { panic!("wire draft") };
    op.side = camcraft_app::operation::WireSide::Left;
    h.run_steps(3);
    press(&mut h, hold);
    press(&mut h, travel);
    assert!(!live(&h).both_pieces_restrained && !live(&h).stock_centered_in_xy_travel);
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    assert!(live(&h).both_pieces_restrained && live(&h).stock_centered_in_xy_travel);
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert!(!live(&h).both_pieces_restrained && !live(&h).stock_centered_in_xy_travel);
}

/// #3207: the sharp-inside-corner option is off by default, its row is
/// on the geometry tab, and Apply stores it as one undoable edit.
#[test]
fn wire_sharp_inside_corners_toggle_applies_and_undoes() {
    let mut h = wire_page();
    h.state_mut().op_tab = super::super::op_tabs::SEC_GEO;
    h.run_steps(3);
    assert!(!draft(&h).sharp_corners, "off by default");
    press(&mut h, "Sharp inside corners at the wire radius");
    assert!(draft(&h).sharp_corners);
    assert!(!live(&h).sharp_corners, "edits wait for Apply");
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    assert!(live(&h).sharp_corners);
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert!(!live(&h).sharp_corners, "one undo restores the default");
}

/// #3216: the closing overlap edits the draft and Apply stores it as
/// one undoable edit, and the side combo offers the centre slit.
#[test]
fn wire_closing_overlap_and_centre_side_apply_and_undo() {
    let mut h = wire_page();
    h.state_mut().op_tab = super::super::op_tabs::SEC_GEO;
    h.run_steps(3);
    assert_eq!(draft(&h).overlap, 0.0, "the plain lap by default");
    assert!(h.query_by_label("Closing overlap").is_some(), "the overlap row shows");
    if let OpParams::WireContour(w) = &mut h.state_mut().op_ui.params {
        w.overlap = 1.5;
    }
    h.run_steps(3);
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    assert_eq!(live(&h).overlap, 1.5);
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert_eq!(live(&h).overlap, 0.0, "one undo restores the plain lap");
    assert!(super::SIDES.iter().any(|s| s.contains("Centre")), "the centre slit is offered as a side");
}


/// #3991: the tangent arc lead is off by default (the straight lead), its
/// row is on the geometry tab, turning it on seeds the default radius,
/// and Apply stores it as one undoable edit.
#[test]
fn wire_tangent_arc_lead_toggle_applies_and_undoes() {
    let mut h = wire_page();
    h.state_mut().op_tab = super::super::op_tabs::SEC_GEO;
    h.run_steps(3);
    assert_eq!(draft(&h).lead_arc_radius, None, "the straight lead by default");
    press(&mut h, "Tangent arc lead-in and lead-out");
    assert_eq!(draft(&h).lead_arc_radius, Some(camcraft_app::operation::DEFAULT_LEAD_ARC_RADIUS));
    assert_eq!(live(&h).lead_arc_radius, None, "edits wait for Apply");
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    assert_eq!(live(&h).lead_arc_radius, Some(camcraft_app::operation::DEFAULT_LEAD_ARC_RADIUS));
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert_eq!(live(&h).lead_arc_radius, None, "one undo restores the straight lead");
}

/// Only the native Agie post reads the open-cut statements (#3996). The
/// frames after the post change let the page draft follow the new document.
fn agie_post(h: &mut Harness<'static, State>) {
    h.state_mut().pending.push_back(CommandKind::SelectPostNamed(camcraft_app::posting::agie::POST.into()));
    h.state_mut().drain_actions();
    h.run_steps(3);
}

fn open_cut(h: &mut Harness<'static, State>) {
    let OpParams::WireContour(op) = &mut h.state_mut().op_ui.params else { panic!("wire draft") };
    op.side = camcraft_app::operation::WireSide::Right;
    h.run_steps(3);
}

/// The two open-cut statements are Agie-only: another wire post does not
/// read them, so its open cut does not show them (#3996).
#[test]
fn open_cut_hides_the_agie_statements_for_another_wire_post() {
    let rows = ["Both pieces clamped through all passes", "Stock centered in installed XY travel"];
    let mut h = wire_page();
    open_cut(&mut h);
    assert!(h.query_by_label("Freed piece captured").is_some(), "the Passes tab shows");
    for row in rows {
        assert!(h.query_by_label(row).is_none(), "{row} shows for a non-Agie post");
    }
    agie_post(&mut h);
    open_cut(&mut h);
    for row in rows {
        assert!(h.query_by_label(row).is_some(), "{row} is missing for the Agie post");
    }
}

/// #4243: the compensation mode is a choice on the geometry tab; the
/// default is computer, and Apply stores the choice as one undoable edit.
#[test]
fn wire_compensation_mode_applies_and_undoes() {
    use camcraft_app::links::Compensation;
    let mut h = wire_page();
    h.state_mut().op_tab = super::super::op_tabs::SEC_GEO;
    h.run_steps(3);
    assert_eq!(draft(&h).compensation, Compensation::Computer, "computer by default");
    show_row(&mut h, "Compensation");
    choose(&mut h, "Compensation", "In control (G41/G42)");
    assert_eq!(draft(&h).compensation, Compensation::Control);
    assert_eq!(live(&h).compensation, Compensation::Computer, "edits wait for Apply");
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    assert_eq!(live(&h).compensation, Compensation::Control, "{}", h.state().status);
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert_eq!(live(&h).compensation, Compensation::Computer, "one undo restores the computer mode");
}

/// #4243: a control mode on an open run shows the command door's own
/// refusal on the page, and Apply refuses it and changes nothing.
#[test]
fn wire_compensation_shows_the_door_refusal() {
    use camcraft_app::links::Compensation;
    let mut h = wire_page();
    h.state_mut().op_tab = super::super::op_tabs::SEC_GEO;
    if let OpParams::WireContour(w) = &mut h.state_mut().op_ui.params {
        w.side = camcraft_app::operation::WireSide::Left;
        w.compensation = Compensation::Wear;
    }
    h.run_steps(3);
    let why = "wear compensation is stated with an open run";
    // #6300: the page shows a state word; the reason is an Issues row.
    assert!(h.query_by_label_contains(why).is_none(), "the page prints no reason");
    assert!(h.query_by_label_contains("Not allowed with these settings - see Issues").is_some(), "the page shows the state word before Apply");
    let rows = crate::egui_app::issues_card::rows::collect(h.state());
    assert!(rows.iter().any(|r| r.cause.contains(why)), "the Issues card holds the reason: {rows:?}");
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    h.run_steps(3);
    assert_eq!(live(&h).compensation, Compensation::Computer, "a refused edit changes no live parameters");
    assert!(h.state().status.contains(why), "the status names the refusal: {}", h.state().status);
}

/// #1953 page law for the wire geometry tab (#4243): the compensation
/// row stands under the side and over the run-out clearance.
#[test]
fn layout_page_wire() {
    let mut h = wire_page();
    h.state_mut().op_tab = super::super::op_tabs::SEC_GEO;
    h.run_steps(3);
    let mut last: Option<(&str, f32)> = None;
    for row in ["Side", "Compensation", "Run-out clearance"] {
        let top = h.get_by_role_and_label(Role::Label, row).rect().top();
        if let Some((prev, y)) = last {
            assert!(top > y, "wire page: {row:?} (top {top}) must be under {prev:?} (top {y})");
        }
        last = Some((row, top));
    }
}
