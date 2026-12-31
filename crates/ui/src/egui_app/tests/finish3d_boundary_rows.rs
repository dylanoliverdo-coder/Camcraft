//! #5591: the boundary pass rows of the 3D Finish Feeds tab. The
//! "Boundary pass first" box and the "Boundary feed" row edit the page
//! draft only; Apply sends one undoable `EditOperationParams`, and one
//! Undo takes both values back. With the box on and a pattern that is not
//! Parallel, the page says by name that the operation will be refused.
//! Provenance: our own page law; asserted structurally (labels, roles,
//! the draft and the world; no pixels).

use super::*;
use camcraft_app::commands::{ImportModel, SetStock};
use camcraft_app::finishing3d::FinishPattern;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use egui::accesskit::Role;

use super::super::finish3d_boundary_row::{BOUNDARY_PASS_LABEL, BOUNDARY_PASS_PARALLEL_ONLY};

const OP: &str = "3D Finish1";
const FEED_ROW: &str = "Boundary feed";

/// The boundary pass and its feed of the operation in the world.
fn live(h: &Harness<'static, ShellUi>) -> Option<(bool, Option<f64>)> {
    let st = &h.state().state;
    model::find_by_name(&st.world, OP).and_then(|e| model::operation_of(&st.world, &e)).and_then(|o| match o.params {
        OpParams::Finish3D { boundary_pass, boundary_feed, .. } => Some((boundary_pass, boundary_feed)),
        _ => None,
    })
}

/// The boundary pass and its feed of the page draft.
fn draft(h: &Harness<'static, ShellUi>) -> Option<(bool, Option<f64>)> {
    match &h.state().state.op_ui.params {
        OpParams::Finish3D { boundary_pass, boundary_feed, .. } => Some((*boundary_pass, *boundary_feed)),
        _ => None,
    }
}

fn apply(h: &mut Harness<'static, ShellUi>) {
    h.get_by_label("Apply").scroll_to_me();
    h.run();
    h.get_by_label("Apply").click();
    h.run();
}

#[test]
fn finish3d_boundary_rows_stage_apply_undo_and_the_parallel_only_line() {
    let mut harness = shell_harness();
    {
        let st = &mut harness.state_mut().state;
        rack(st, &["BN-0600"]);
        let prism = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 10.0));
        st.history.execute(&st.world, ImportModel::from_mesh("Prism", prism));
        let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: 12.0 };
        st.history.execute(&st.world, SetStock::new(&st.world, stock, Location::default()).expect("stock"));
        crate::actions::add_operation(st, camcraft_app::operation::OpType::Finish3D as usize);
        st.op_tab = super::super::op_tabs::SECTIONS.iter().position(|s| *s == "Feeds").expect("a Feeds tab");
    }
    harness.run_steps(2);
    if let OpParams::Finish3D { pattern, .. } = &mut harness.state_mut().state.op_ui.params {
        *pattern = FinishPattern::Parallel;
    } else {
        panic!("the draft is not a 3D Finish");
    }
    harness.run();
    apply(&mut harness);
    assert_eq!(live(&harness), Some((false, None)), "a new 3D Finish has no boundary pass");

    // Off: the box is there, the feed row and the consequence line are not.
    harness.get_by_role_and_label(Role::CheckBox, BOUNDARY_PASS_LABEL).scroll_to_me();
    harness.run();
    assert!(harness.query_by_label(FEED_ROW).is_none(), "the feed row shows only with the pass on");
    assert!(harness.query_by_label_contains(BOUNDARY_PASS_PARALLEL_ONLY).is_none());

    // The box stages the draft; nothing reaches the world before Apply.
    harness.get_by_role_and_label(Role::CheckBox, BOUNDARY_PASS_LABEL).click();
    harness.run();
    assert_eq!(draft(&harness), Some((true, None)), "the box stages the pass, the feed stays Auto");
    assert!(harness.query_all_by_label(FEED_ROW).next().is_some(), "the feed row appears with the pass on");
    assert!(
        harness.query_by_label_contains(BOUNDARY_PASS_PARALLEL_ONLY).is_none(),
        "no refusal line on the Parallel pattern"
    );
    assert!(
        !harness.state().state.pending.iter().any(|c| matches!(c, CommandKind::EditOperationParams { .. })),
        "the box stages the draft only; Apply commits"
    );
    assert_eq!(live(&harness), Some((false, None)), "the world is untouched before Apply");

    // Unticking the feed row's Auto states a feed: the operation's own.
    let op_feed = match &harness.state().state.op_ui.params {
        OpParams::Finish3D { feed, .. } => *feed,
        _ => panic!("kind drift"),
    };
    harness.get_all_by_label("Auto").last().expect("the feed row's Auto").scroll_to_me();
    harness.run();
    harness.get_all_by_label("Auto").last().expect("the feed row's Auto").click();
    harness.run();
    assert_eq!(draft(&harness), Some((true, Some(op_feed))), "Auto off states the operation's feed");
    // The user's own number, as the field would commit it.
    if let OpParams::Finish3D { boundary_feed, .. } = &mut harness.state_mut().state.op_ui.params {
        *boundary_feed = Some(250.0);
    }
    harness.run();

    apply(&mut harness);
    assert_eq!(live(&harness), Some((true, Some(250.0))), "Apply carries the pass and its feed to the world");

    // One Undo takes both back.
    harness.input_mut().events.push(Event::ModifiersChanged(Modifiers::COMMAND));
    harness.input_mut().events.push(Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    harness.run_steps(2);
    assert_eq!(live(&harness), Some((false, None)), "one Undo restores the operation without the pass");

    // On another pattern the page names the refusal, and only with the box on.
    harness.state_mut().state.sync_ops_ui();
    if let OpParams::Finish3D { pattern, boundary_pass, .. } = &mut harness.state_mut().state.op_ui.params {
        (*pattern, *boundary_pass) = (FinishPattern::Scallop, true);
    }
    harness.run();
    assert!(
        harness.query_by_label_contains(BOUNDARY_PASS_PARALLEL_ONLY).is_some(),
        "Scallop with the pass on shows the Parallel-only line"
    );
    if let OpParams::Finish3D { boundary_pass, .. } = &mut harness.state_mut().state.op_ui.params {
        *boundary_pass = false;
    }
    harness.run();
    assert!(
        harness.query_by_label_contains(BOUNDARY_PASS_PARALLEL_ONLY).is_none(),
        "Scallop with the pass off shows no refusal line"
    );
}
