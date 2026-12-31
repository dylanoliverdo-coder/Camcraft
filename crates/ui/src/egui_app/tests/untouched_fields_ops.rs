//! #5038: the direct number fields of the operation pages, the model
//! page, the viewport bar and the post options. Each is clicked in and
//! left by Tab without typing: the value keeps its bits and the command
//! history does not change.
//! Provenance: our own keyboard tests over the shipping pages.

use std::collections::BTreeMap;

use camcraft_app::post::options::{DeclaredOption, OptionKind, OptionValue};

use super::untouched_fields::{Leave, click_in_and_out};
use super::*;

/// Click `label` in and out by Tab; the history keeps its length.
fn pin(h: &mut Harness<'static, ShellUi>, label: &str) {
    let done = h.state().state.history.done_len();
    click_in_and_out(h, label, 0, Leave::Tab, "");
    assert_eq!(h.state().state.history.done_len(), done, "{label}: history");
    assert!(h.state().state.pending.is_empty(), "{label}: no command queued");
}

#[test]
fn deburr_number_of_passes_left_untouched_keeps_the_draft() {
    let mut h = super::ma_deburr_page::page(super::super::op_tabs::SEC_GEO);
    let passes = |h: &Harness<'static, ShellUi>| match &h.state().state.op_ui.params {
        OpParams::MultiAxisDeburr { sizing, .. } => sizing.passes,
        _ => panic!("Multi-Axis Deburr parameters"),
    };
    let before = passes(&h);
    pin(&mut h, "Number of passes");
    assert_eq!(passes(&h), before);
}

#[test]
fn adaptive_optimal_load_left_untouched_keeps_the_draft() {
    const LOAD: f64 = 0.146_446_609_406_726_24;
    let mut h = shell_harness();
    let cur = h.state().state.op_ui.params.clone();
    let mut params = crate::operations::retype(&cur, 5);
    if let OpParams::Adaptive2D { optimal_load, .. } = &mut params {
        *optimal_load = LOAD;
    }
    h.state_mut().state.op_ui.params = params;
    h.state_mut().state.op_tab = super::super::op_tabs::SEC_PASSES;
    h.run_steps(3);
    pin(&mut h, super::super::load_field::OPTIMAL_LOAD_LABEL);
    let OpParams::Adaptive2D { optimal_load, .. } = &h.state().state.op_ui.params else { panic!("2D Adaptive draft") };
    assert_eq!(optimal_load.to_bits(), LOAD.to_bits(), "the load is not re-rounded");
}

/// The spindle speed as rpm and as surface speed: the surface speed shows
/// one decimal, so a re-parse of its text would change the rpm.
#[test]
fn spindle_speed_left_untouched_sends_no_command() {
    for as_vc in [false, true] {
        let mut h = shell_harness();
        h.run();
        h.state_mut().state.spindle_as_vc = as_vc;
        h.get_by_label("Tool group").click();
        h.run_steps(3);
        pin(&mut h, "Spindle speed");
    }
}

#[test]
fn mesh_repair_hole_size_left_untouched_keeps_its_value() {
    let mut h = shell_harness();
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    crate::actions::target(&mut h.state_mut().state, UiTarget::Model("Block".into()));
    h.run_steps(3);
    h.get_by_label("Mesh repair").scroll_to_me();
    h.run_steps(3);
    h.get_by_label("Mesh repair").click();
    h.run_steps(3);
    let before = h.state().state.repair_ui.max_hole_edges;
    pin(&mut h, "Largest hole to fill (edges)");
    assert_eq!(h.state().state.repair_ui.max_hole_edges, before);
}

#[test]
fn viewport_snap_steps_left_untouched_keep_their_bits() {
    let mut h = super::body_turn::turning_block();
    h.state_mut().state.handle_bar.rotate_snap_deg = 7.123_456_789;
    h.run_steps(2);
    pin(&mut h, "Rotate snap step");
    assert_eq!(h.state().state.handle_bar.rotate_snap_deg.to_bits(), 7.123_456_789_f64.to_bits());
    for unit in [Unit::Millimeters, Unit::Inches] {
        let mut h = super::body_drag::moving_block();
        h.state_mut().state.pending.push_back(CommandKind::SetUnits(unit));
        h.run_steps(2);
        h.state_mut().state.history.mark_clean();
        h.state_mut().state.handle_bar.move_snap_mm = 1.234_567_891;
        h.run_steps(2);
        pin(&mut h, "Move snap step");
        assert_eq!(h.state().state.handle_bar.move_snap_mm.to_bits(), 1.234_567_891_f64.to_bits(), "{unit:?}");
    }
}

fn option(key: &str, title: &str, kind: OptionKind, default: OptionValue) -> DeclaredOption {
    DeclaredOption { key: key.into(), title: title.into(), description: String::new(), group: String::new(), kind, default }
}

#[test]
fn post_script_number_options_left_untouched_keep_their_values() {
    let schema = vec![
        option("seq", "First sequence number", OptionKind::Integer { min: Some(1), max: Some(999_999) }, OptionValue::Int(10)),
        option("tol", "Arc tolerance", OptionKind::Number { min: None, max: None }, OptionValue::Float(0.012_345_678_9)),
    ];
    let values: BTreeMap<String, OptionValue> =
        [("seq".to_owned(), OptionValue::Int(17)), ("tol".to_owned(), OptionValue::Float(0.012_345_678_912))].into();
    for title in ["First sequence number", "Arc tolerance"] {
        let schema = schema.clone();
        let mut h = Harness::builder().with_size(Vec2::new(600.0, 400.0)).build_ui_state(
            move |ui, p: &mut (BTreeMap<String, OptionValue>, usize)| {
                let mut reset = false;
                if super::super::post_script_options::render_draft(ui, "pin", &schema, &mut p.0, false, false, &mut reset) {
                    p.1 += 1;
                }
            },
            (values.clone(), 0),
        );
        h.run();
        click_in_and_out(&mut h, title, 0, Leave::Tab, "");
        assert_eq!(h.state().0, values, "{title}: values");
        assert_eq!(h.state().1, 0, "{title}: no change reported");
    }
}

/// #5038: the wire page's Taper angle and Tab count fields, clicked in
/// and left by Tab without typing, keep the draft's bits and add no
/// history step.
#[test]
fn wire_number_fields_left_untouched_keep_the_draft() {
    use super::super::wire_page::tests::{draft, wire_page};
    for (tab, label) in [(super::super::op_tabs::SEC_GEO, "Taper angle"), (super::super::op_tabs::SEC_PASSES, "Tab count")] {
        let mut h = wire_page();
        if let OpParams::WireContour(w) = &mut h.state_mut().op_ui.params {
            w.taper_deg = 1.234_567_891_234;
            w.tabs = Some(camcraft_app::operation::WireTabs { count: Some(3), ..Default::default() });
        }
        h.state_mut().op_tab = tab;
        h.run_steps(3);
        let before = (draft(&h).taper_deg.to_bits(), draft(&h).tabs.as_ref().and_then(|t| t.count));
        let done = h.state().history.done_len();
        click_in_and_out(&mut h, label, 0, Leave::Tab, "");
        assert_eq!((draft(&h).taper_deg.to_bits(), draft(&h).tabs.as_ref().and_then(|t| t.count)), before, "{label}: draft");
        assert_eq!(h.state().history.done_len(), done, "{label}: history");
    }
}

/// A draw never writes a value: a stored value outside the field's range
/// (from a file or an older build) shows as it is. Only an edit by the
/// user clamps it. Class pin 1: a ranged draft field (wire taper, -45..45).
#[test]
fn an_out_of_range_draft_value_is_kept_when_drawn() {
    use super::super::wire_page::tests::{draft, wire_page};
    let mut h = wire_page();
    if let OpParams::WireContour(w) = &mut h.state_mut().op_ui.params {
        w.taper_deg = 60.0;
    }
    h.state_mut().op_tab = super::super::op_tabs::SEC_GEO;
    let done = h.state().history.done_len();
    h.run_steps(3);
    assert!(h.query_by_label("Taper angle").is_some(), "the taper field draws");
    assert_eq!(draft(&h).taper_deg.to_bits(), 60.0_f64.to_bits(), "the draft keeps its taper");
    assert_eq!(h.state().history.done_len(), done, "history");
    assert!(h.state().pending.is_empty(), "no command queued");
}

/// Class pin 2: a ranged state field outside the draft (the viewport's
/// snap steps, 0.1..360 degrees and 0.001..10000 mm).
#[test]
fn out_of_range_snap_steps_are_kept_when_drawn() {
    let mut h = super::body_turn::turning_block();
    h.state_mut().state.handle_bar.rotate_snap_deg = 400.0;
    let done = h.state().state.history.done_len();
    h.run_steps(3);
    assert!(h.query_by_label("Rotate snap step").is_some(), "the rotate snap field draws");
    assert_eq!(h.state().state.handle_bar.rotate_snap_deg.to_bits(), 400.0_f64.to_bits(), "rotate snap");
    assert_eq!(h.state().state.history.done_len(), done, "rotate: history");
    let mut h = super::body_drag::moving_block();
    h.state_mut().state.handle_bar.move_snap_mm = 0.000_5;
    let done = h.state().state.history.done_len();
    h.run_steps(3);
    assert!(h.query_by_label("Move snap step").is_some(), "the move snap field draws");
    assert_eq!(h.state().state.handle_bar.move_snap_mm.to_bits(), 0.000_5_f64.to_bits(), "move snap");
    assert_eq!(h.state().state.history.done_len(), done, "move: history");
}
