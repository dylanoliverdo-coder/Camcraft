//! A look at an operation page changes nothing: a row draws a number that is
//! out of its range, or one that the file does not have, and writes only what
//! the user types, also while the user clicks beside it.
//! Gate map: covers ui::egui_app (mill2d_page, turning_more_page, sheet_tabs_page).
//! Provenance: our own tests; no vendor material.

use super::*;
use crate::egui_app::op_tabs::SEC_HEIGHTS;
use camcraft_app::operation::{Height, OpType, seed_params};

fn params_of(h: &H, name: &str) -> OpParams {
    let w = &h.state().state.world;
    model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).unwrap_or_else(|| panic!("no {name}")).params
}

fn open_at(h: &mut H, name: &str, kind: OpType, section: usize) {
    let st = &mut h.state_mut().state;
    crate::actions::target(st, UiTarget::Operation(name.into()));
    st.pending.push_back(CommandKind::Select(Some(name.into())));
    st.op_groups.show_only(kind, section);
    st.op_tab = section;
    h.run_steps(4);
}

/// Click into `field` and out of it, then leave the page.
fn look_and_leave(h: &mut H, field: &str) {
    h.get_by_role_and_label(Role::SpinButton, field).click();
    h.run_steps(2);
    h.key_press(Key::Tab);
    h.run_steps(3);
    assert!(!h.state().state.has_page_edits(), "a click beside the row is no edit of it");
    h.state_mut().state.close_property_editor();
    h.run_steps(3);
}

#[test]
fn a_tab_count_out_of_the_rows_range_stays() {
    let mut h = shell_harness();
    let mut p = params_of(&h, "Contour1");
    if let OpParams::Contour { tab_count, .. } = &mut p {
        *tab_count = 100;
    }
    h.state_mut().state.run(CommandKind::EditOperationParams { name: "Contour1".into(), params: p.clone() });
    assert_eq!(params_of(&h, "Contour1"), p);
    open_at(&mut h, "Contour1", OpType::Contour, SEC_PASSES);
    look_and_leave(&mut h, "Tab width");
    assert_eq!(params_of(&h, "Contour1"), p);
    // A typed count is still brought into the range.
    open_at(&mut h, "Contour1", OpType::Contour, SEC_PASSES);
    crate::egui_app::tests::untouched_fields::type_digits(&mut h, "Tab count", 0, "7");
    assert!(matches!(h.state().state.op_ui.params, OpParams::Contour { tab_count: 7, .. }));
}

#[test]
fn a_face_without_a_stepdown_gets_none_from_a_look() {
    let mut h = shell_harness();
    let mut p = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { clearance_z, cut_z, top_z, stepdown, .. } = &mut p {
        (*clearance_z, *cut_z, *top_z, *stepdown) = (Height::fixed(45.0), Height::fixed(28.0), Some(Height::fixed(30.0)), None);
    }
    h.state_mut().state.run(CommandKind::CreateOperation { name: "F9".into(), tool: "EM-0600-4FL".into(), src: SrcRef::Stock, params: p });
    let p = params_of(&h, "F9");
    assert!(matches!(p, OpParams::Face { stepdown: None, top_z: Some(_), .. }), "{p:?}");
    open_at(&mut h, "F9", OpType::Face, SEC_HEIGHTS);
    if h.query_by_label("Stage down to Cut Z").is_none() {
        h.get_by_label("Levels").click();
        h.run_steps(3);
    }
    look_and_leave(&mut h, "Stepdown");
    assert_eq!(params_of(&h, "F9"), p, "nobody stated a stepdown");
    open_at(&mut h, "F9", OpType::Face, SEC_HEIGHTS);
    crate::egui_app::tests::untouched_fields::type_digits(&mut h, "Stepdown", 0, "0.5");
    assert!(matches!(h.state().state.op_ui.params, OpParams::Face { stepdown: Some(s), .. } if s == 0.5));
}

/// The count of the automatic tabs of a sheet cut: a look keeps a number that
/// is out of the row's range (1 to 256); a typed one is taken.
#[test]
fn an_automatic_tab_count_of_a_sheet_cut_changes_only_when_typed() {
    use camcraft_app::operation::JetTabsOp;
    use camcraft_app::units::Unit;
    use camcraft_app::waterjet::AutoTabs;
    let tabs = JetTabsOp { count: 1, width: 1.0, at: vec![[0.0, 0.0]], auto: Some(AutoTabs::Count(300)), ..JetTabsOp::default() };
    let mut h = Harness::builder().with_size(Vec2::new(700.0, 700.0)).build_ui_state(
        |ui, t: &mut Option<JetTabsOp>| crate::egui_app::sheet_tabs_page::tab_fields(ui, Unit::Millimeters, t),
        Some(tabs),
    );
    let auto = |h: &Harness<'static, Option<JetTabsOp>>| h.state().as_ref().and_then(|t| t.auto);
    h.run_steps(3);
    assert_eq!(auto(&h), Some(AutoTabs::Count(300)), "a look keeps the file's count");
    crate::egui_app::tests::untouched_fields::type_digits(&mut h, "Automatic tabs count", 0, "7");
    assert_eq!(auto(&h), Some(AutoTabs::Count(7)), "a typed count is taken");
}

/// The finishing passes of Multi-pass turning, as above (1 to 64).
#[test]
fn the_finishing_passes_of_multi_pass_turning_change_only_when_typed() {
    let mut h = shell_harness();
    let mut p = seed_params(OpType::MultiPassTurning.ordinal());
    if let OpParams::MultiPassTurning { passes, .. } = &mut p {
        *passes = 100;
    }
    h.state_mut().state.op_ui.params = p;
    h.state_mut().state.op_tab = SEC_PASSES;
    h.run_steps(4);
    let passes = |h: &H| match &h.state().state.op_ui.params {
        OpParams::MultiPassTurning { passes, .. } => *passes,
        _ => panic!("the draft is a Multi-pass turning"),
    };
    assert!(h.query_by_label("Finishing passes").is_some(), "the row draws");
    assert_eq!(passes(&h), 100, "a look keeps the file's count");
    crate::egui_app::tests::untouched_fields::type_digits(&mut h, "Finishing passes", 0, "7");
    assert_eq!(passes(&h), 7, "a typed count is taken");
}
