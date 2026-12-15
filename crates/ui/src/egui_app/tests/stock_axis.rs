//! #2576: the Stock page's axis choice - Along Z / X / Y / Custom - lands
//! the whole turn through one undoable `SetStock`, reads a turned stock
//! back, and says before any simulation when the simulation cannot cut
//! the drafted stock. #5271: Fit to Models queues that same `SetStockPose`
//! before the fit, so a fit along a drafted-but-unapplied axis runs
//! along that axis, the draft survives the round-trip, and undo walks
//! both commands back. #5284 review: the page validates the whole draft
//! before it queues, so a refused pose or a refused fit queues nothing
//! and leaves the document unchanged.
//! Provenance: our own page law over the real shell.

use super::*;
use camcraft_app::geometry::stock_axis::{StockAxis, stock_axis_rot};
use camcraft_app::stock::StockShape;
use crate::state::SIM_NOTE_TILTED;

type H = Harness<'static, ShellUi>;

/// The seeded shell on the Stock page, with a 40 x 100 cylinder set
/// upright through the page's command.
fn stock_page_with_cylinder() -> H {
    // A tall window, so Apply is on screen under the axis rows.
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.ui_target = UiTarget::Stock;
    let cyl = StockShape::Cylinder { diameter: 40.0, height: 100.0 };
    h.state_mut().state.pending.push_back(CommandKind::SetStockPose { shape: cyl, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0] });
    h.run_steps(3);
    h
}

/// The stored turn of the active setup's stock.
fn stock_rot(h: &H) -> [f64; 4] {
    let world = &h.state().state.world;
    let name = camcraft_app::setup::stock_entity_name(world, camcraft_app::setup::active(world).as_deref());
    let Some(stock) = camcraft_app::model::find_by_name(world, &name) else {
        panic!("no stock entity {name}");
    };
    camcraft_app::model::transform_of(world, &stock).unwrap_or_default().rot
}

fn same_turn(a: [f64; 4], b: [f64; 4]) -> bool {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    1.0 - dot.abs() <= 1e-9
}

/// The X preset's turn.
fn x_turn() -> [f64; 4] {
    let Some(x) = stock_axis_rot(StockAxis::X, [0.0; 3]) else { panic!("the X preset has a turn") };
    x
}

/// The axis radios and the custom angle rows are labelled widgets; the
/// angle rows show only for Custom.
#[test]
fn the_stock_page_offers_the_stock_axis_and_custom_angles() {
    let mut h = stock_page_with_cylinder();
    for label in ["Stock axis", "Along Z", "Along X", "Along Y", "Custom"] {
        assert!(h.query_by_label(label).is_some(), "the page shows {label:?}");
    }
    assert!(h.query_by_label("Turn about Z (yaw)").is_none(), "no angle rows for Along Z");
    h.get_by_label("Custom").click();
    h.run_steps(2);
    assert_eq!(h.state().state.stock_ui.axis, StockAxis::Custom);
    for label in ["Turn about Z (yaw)", "Tilt about Y (pitch)", "Tilt about X (roll)"] {
        assert!(h.query_by_label(label).is_some(), "Custom shows {label:?}");
    }
}

/// Apply sends the axis choice as the stock's turn; undo restores the
/// previous turn, and the page reads each one back.
#[test]
fn apply_lays_the_stock_along_x_and_undo_stands_it_up_again() {
    let mut h = stock_page_with_cylinder();
    assert!(same_turn(stock_rot(&h), [0.0, 0.0, 0.0, 1.0]));
    h.get_by_label("Along X").click();
    h.run_steps(2);
    h.get_by_label("Apply").click();
    h.run_steps(3);
    let Some(x) = stock_axis_rot(StockAxis::X, [0.0; 3]) else { panic!("the X preset has a turn") };
    assert!(same_turn(stock_rot(&h), x), "Apply stored the X turn: {:?}", stock_rot(&h));
    assert_eq!(h.state().state.stock_ui.axis, StockAxis::X, "the page reads the X turn back");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(same_turn(stock_rot(&h), [0.0, 0.0, 0.0, 1.0]), "undo restores the upright turn");
    assert_eq!(h.state().state.stock_ui.axis, StockAxis::Z, "the page reads the upright turn back");
}

/// A custom turn stored in the document reads back as Custom with its
/// angles.
#[test]
fn a_custom_turn_reads_back_with_its_angles() {
    let mut h = stock_page_with_cylinder();
    let Some(rot) = stock_axis_rot(StockAxis::Custom, [30.0, 10.0, 0.0]) else { panic!("finite angles") };
    let box_ = StockShape::Box { dx: 50.0, dy: 40.0, dz: 20.0 };
    h.state_mut().state.pending.push_back(CommandKind::SetStockPose { shape: box_, pos: [0.0; 3], rot });
    h.run_steps(3);
    let s = &h.state().state.stock_ui;
    assert_eq!(s.axis, StockAxis::Custom);
    for (got, want) in s.angles_deg.iter().zip([30.0, 10.0, 0.0]) {
        assert!((got - want).abs() < 1e-6, "angles {:?}", s.angles_deg);
    }
    assert!(h.query_by_label(SIM_NOTE_TILTED).is_some(), "a tilted stock gets the plain note");
}

/// A cylinder or a box laid along Y gets no note, since the simulation
/// cuts both (#2758); a tilted draft gets the plain note.
#[test]
fn a_laid_stock_shows_no_simulation_note_and_a_tilted_one_does() {
    let mut h = stock_page_with_cylinder();
    assert!(h.query_by_label(SIM_NOTE_TILTED).is_none(), "an upright cylinder has no note");
    h.get_by_label("Along Y").click();
    h.run_steps(2);
    assert!(h.query_by_label(SIM_NOTE_TILTED).is_none(), "a cylinder along Y is cut");
    h.state_mut().state.stock_ui.shape = 0;
    h.run_steps(2);
    assert!(h.query_by_label(SIM_NOTE_TILTED).is_none(), "a box along Y is cut");
    h.state_mut().state.stock_ui.axis = StockAxis::Custom;
    h.state_mut().state.stock_ui.angles_deg = [0.0, 20.0, 0.0];
    h.run_steps(2);
    assert!(h.query_by_label(SIM_NOTE_TILTED).is_some(), "a tilted draft has the note");
}

/// The active setup's stock definition.
fn stock_def(h: &H) -> Option<StockShape> {
    let world = &h.state().state.world;
    let name = camcraft_app::setup::stock_entity_name(world, camcraft_app::setup::active(world).as_deref());
    camcraft_app::model::find_by_name(world, &name).and_then(|e| camcraft_app::model::stock_def_of(world, &e))
}

/// #5271: with the axis drafted to X, one Fit to Models click queues the
/// drafted `SetStockPose` before the fit; both run, the stock stands
/// along X with the fit wrapped around the models, and the page reads the
/// X axis back. Undo walks the fit and then the pose back.
#[test]
fn fit_to_models_applies_the_drafted_axis_first() {
    let mut h = stock_page_with_cylinder();
    h.get_by_label("Along X").click();
    h.run_steps(2);
    h.get_by_label("Fit to Models").click();
    h.run_steps(1);
    {
        let q: Vec<_> = h.state().state.pending.iter().collect();
        assert_eq!(q.len(), 2, "one click queues the pose and the fit: {q:?}");
        let Some(CommandKind::SetStockPose { shape: StockShape::Cylinder { diameter: 40.0, height: 100.0 }, pos: [0.0, 0.0, 0.0], rot }) = q.first() else {
            panic!("the drafted pose is queued first, got {:?}", q.first());
        };
        assert!(same_turn(*rot, x_turn()), "the pose carries the drafted X turn: {rot:?}");
        assert!(matches!(q.get(1), Some(CommandKind::StockFit { shape: 1, .. })), "the fit is queued second: {:?}", q.get(1));
    }
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    assert!(same_turn(stock_rot(&h), x_turn()), "the fit kept the drafted X turn: {:?}", stock_rot(&h));
    assert_eq!(h.state().state.stock_ui.axis, StockAxis::X, "the page reads the applied X axis back after the fit");
    match stock_def(&h) {
        Some(StockShape::Cylinder { diameter, height }) => {
            // The seeded models are a 60 x 60 x 30 block: no fit wrapper of
            // it is the applied 40 x 100 cylinder, so a different size is
            // the fit's own mark.
            assert!(
                (diameter - 40.0).abs() > 1e-6 || (height - 100.0).abs() > 1e-6,
                "the fit wrapped the models, got {diameter} x {height}"
            );
        }
        other => panic!("the fitted stock is a cylinder, got {other:?}"),
    }
    // Undo walks the fit back first: the applied 40 x 100 cylinder along X.
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(same_turn(stock_rot(&h), x_turn()), "the fit's undo keeps the X turn: {:?}", stock_rot(&h));
    match stock_def(&h) {
        Some(StockShape::Cylinder { diameter: 40.0, height: 100.0 }) => {}
        other => panic!("the fit's undo restores the applied cylinder, got {other:?}"),
    }
    // The pose's undo stands the stock upright again.
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(same_turn(stock_rot(&h), [0.0, 0.0, 0.0, 1.0]), "the pose's undo restores the upright turn");
    assert_eq!(h.state().state.stock_ui.axis, StockAxis::Z, "the page reads the upright turn back");
}

/// The per-side fit queues the drafted pose first too, and undo walks
/// both commands back to the stock the draft started from.
#[test]
fn the_per_side_fit_applies_the_drafted_axis_first() {
    let mut h = stock_page_with_cylinder();
    {
        let s = &mut h.state_mut().state.stock_ui;
        s.shape = 0;
        s.fit_per_side = true;
        s.axis = StockAxis::Y;
    }
    h.run_steps(2);
    h.get_by_label("Fit to Models").click();
    h.run_steps(1);
    {
        let q: Vec<_> = h.state().state.pending.iter().collect();
        assert_eq!(q.len(), 2, "one click queues the pose and the per-side fit: {q:?}");
        assert!(matches!(q.first(), Some(CommandKind::SetStockPose { .. })), "the drafted pose is queued first: {q:?}");
        assert!(matches!(q.get(1), Some(CommandKind::StockFitSides { .. })), "the per-side fit is queued second: {:?}", q.get(1));
    }
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    let Some(y) = stock_axis_rot(StockAxis::Y, [0.0; 3]) else { panic!("the Y preset has a turn") };
    assert!(same_turn(stock_rot(&h), y), "the per-side fit kept the drafted Y turn: {:?}", stock_rot(&h));
    assert_eq!(h.state().state.stock_ui.axis, StockAxis::Y, "the page reads the applied Y axis back");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(same_turn(stock_rot(&h), [0.0, 0.0, 0.0, 1.0]), "both undos restore the upright turn");
    assert_eq!(h.state().state.stock_ui.axis, StockAxis::Z, "the page reads the upright turn back");
}

/// A draft whose Custom angle is not a number refuses the fit - the fit
/// is defined to apply the draft first, and a broken draft applies to
/// nothing (the same refusal Apply shows).
#[test]
fn a_fit_with_a_broken_custom_angle_refuses_and_queues_nothing() {
    let mut h = stock_page_with_cylinder();
    {
        let s = &mut h.state_mut().state.stock_ui;
        s.axis = StockAxis::Custom;
        s.angles_deg = [f64::NAN, 0.0, 0.0];
    }
    h.run_steps(2);
    h.get_by_label("Fit to Models").click();
    h.run_steps(1);
    assert!(h.state().state.pending.is_empty(), "a broken draft queues nothing: {:?}", h.state().state.pending);
    assert_eq!(
        h.state().state.status,
        "stock not set: a turn angle is not a number",
        "the fit refuses with Apply's own refusal"
    );
}

/// A draft whose shape the `SetStock` construction refuses blocks the
/// fit: nothing queues, the pose's own refusal shows, and the document
/// keeps the applied stock - the fit never runs on the old pose and the
/// refusal is never cleared by a later command (#5284 review, blocker 1).
#[test]
fn a_refused_pose_blocks_the_fit() {
    let mut h = stock_page_with_cylinder();
    {
        let s = &mut h.state_mut().state.stock_ui;
        s.axis = StockAxis::X;
        s.diameter = 0.0;
    }
    h.run_steps(2);
    h.get_by_label("Fit to Models").click();
    h.run_steps(1);
    assert!(h.state().state.pending.is_empty(), "a refused pose queues nothing: {:?}", h.state().state.pending);
    assert!(
        h.state().state.status.starts_with("stock not set: invalid parameters: stock parameters must be finite and positive"),
        "the pose's own refusal shows: {}",
        h.state().state.status
    );
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    assert!(
        same_turn(stock_rot(&h), [0.0, 0.0, 0.0, 1.0]),
        "the fit never ran on the old pose: {:?}",
        stock_rot(&h)
    );
    match stock_def(&h) {
        Some(StockShape::Cylinder { diameter: 40.0, height: 100.0 }) => {}
        other => panic!("the fit left the applied stock alone, got {other:?}"),
    }
}

/// A fit with nothing to wrap leaves the document unchanged: nothing
/// queues, the fit's own refusal shows, no stock entity is created and
/// no undo entry is left - the pose the fit would have applied first
/// never lands either (#5284 review, blocker 2).
#[test]
fn a_refused_fit_leaves_the_document_unchanged() {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::blank());
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(2);
    assert!(!h.state().state.history.can_undo(), "a fresh document has no history");
    h.get_by_label("Fit to Models").click();
    h.run_steps(1);
    assert!(h.state().state.pending.is_empty(), "a refused fit queues nothing: {:?}", h.state().state.pending);
    assert_eq!(
        h.state().state.status,
        "nothing to fit: no models in the document",
        "the fit's own refusal shows"
    );
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    let world = &h.state().state.world;
    let name = camcraft_app::setup::stock_entity_name(world, camcraft_app::setup::active(world).as_deref());
    assert!(camcraft_app::model::find_by_name(world, &name).is_none(), "no stock entity was created");
    assert!(!h.state().state.history.can_undo(), "no undo entry was left behind");
}
