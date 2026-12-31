//! #2576: the Stock page's axis choice - Along Z / X / Y / Custom - lands
//! the whole turn through one undoable `SetStock`, reads a turned stock
//! back, and says before any simulation when the simulation cannot cut
//! the stock. Flow slice 6: the choice lands at once, one undo step.
//! #5271: "Around the model" with a turned stock wraps the model along that
//! axis, in the same step. #5284 review: a refused edit queues nothing,
//! leaves the document unchanged, and the fields read the document back.
//! Provenance: our own page law over the real shell.

use super::*;
use camcraft_app::geometry::stock_axis::{StockAxis, stock_axis_rot};
use camcraft_app::stock::StockShape;
use crate::state::SIM_NOTE_TILTED;

type H = Harness<'static, ShellUi>;

/// The seeded shell on the Stock page, with a 40 x 100 cylinder set
/// upright through the page's command.
fn stock_page_with_cylinder() -> H {
    // A tall window, so the whole page is on screen.
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.ui_target = UiTarget::Stock;
    let cyl = StockShape::Cylinder { diameter: 40.0, height: 100.0 };
    h.state_mut().state.pending.push_back(CommandKind::SetStockPose { shape: cyl, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0] });
    h.run_steps(3);
    // The axis rows are folded, and the numbers of the block are its size.
    h.pick_choice("Size", "Fixed size");
    h.get_by_label("Position and rotation").click();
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

/// The axis choice is the stock's turn at once; undo restores the previous
/// turn, and the page reads each one back.
#[test]
fn the_axis_choice_lays_the_stock_along_x_and_undo_stands_it_up_again() {
    let mut h = stock_page_with_cylinder();
    assert!(same_turn(stock_rot(&h), [0.0, 0.0, 0.0, 1.0]));
    let steps = h.state().state.history.done_len();
    h.get_by_label("Along X").click();
    h.run_steps(4);
    assert!(same_turn(stock_rot(&h), x_turn()), "the click stored the X turn: {:?}", stock_rot(&h));
    assert_eq!(h.state().state.history.done_len(), steps + 1);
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

/// #5271: a cylinder along X that goes "Around the model" keeps its X turn
/// and wraps the model on that axis, in one step. Undo gives the block back.
#[test]
fn around_the_model_wraps_the_model_along_the_axis_of_the_stock() {
    let mut h = stock_page_with_cylinder();
    h.get_by_label("Along X").click();
    h.run_steps(4);
    let steps = h.state().state.history.done_len();
    h.pick_choice("Size", "Around the model");
    h.run_steps(2);
    assert_eq!(h.state().state.history.done_len(), steps + 1, "one step");
    assert!(same_turn(stock_rot(&h), x_turn()), "the fit kept the X turn: {:?}", stock_rot(&h));
    // The seeded model is a 60 x 60 x 30 block; the bar along X is 2 longer
    // at each end.
    match stock_def(&h) {
        Some(StockShape::Cylinder { height, .. }) => assert!((height - 64.0).abs() < 1e-6, "{height}"),
        other => panic!("the fitted stock is a cylinder, got {other:?}"),
    }
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(same_turn(stock_rot(&h), x_turn()));
    assert_eq!(stock_def(&h), Some(StockShape::Cylinder { diameter: 40.0, height: 100.0 }));
}

/// The turn of a stock around the model fits it again on the new axis.
#[test]
fn a_new_axis_around_the_model_fits_the_stock_again() {
    let mut h = stock_page_with_cylinder();
    h.pick_choice("Size", "Around the model");
    h.run_steps(2);
    match stock_def(&h) {
        Some(StockShape::Cylinder { height, .. }) => assert!((height - 34.0).abs() < 1e-6, "upright: {height}"),
        other => panic!("a cylinder, got {other:?}"),
    }
    let steps = h.state().state.history.done_len();
    h.get_by_label("Along Y").click();
    h.run_steps(4);
    assert_eq!(h.state().state.history.done_len(), steps + 1, "one step");
    match stock_def(&h) {
        Some(StockShape::Cylinder { height, .. }) => assert!((height - 64.0).abs() < 1e-6, "along Y: {height}"),
        other => panic!("a cylinder, got {other:?}"),
    }
}

/// An angle that is not a number is refused, queues nothing, and the fields
/// read the document back.
#[test]
fn a_broken_custom_angle_is_refused_and_queues_nothing() {
    let mut h = stock_page_with_cylinder();
    {
        let s = &mut h.state_mut().state.stock_ui;
        s.axis = StockAxis::Custom;
        s.angles_deg = [f64::NAN, 0.0, 0.0];
        s.edit = Some(crate::state::StockEdit::Fit);
    }
    h.run_steps(1);
    assert!(h.state().state.pending.is_empty(), "a broken draft queues nothing: {:?}", h.state().state.pending);
    assert_eq!(h.state().state.status, "stock not set: a turn angle is not a number");
    h.run_steps(2);
    assert_eq!(h.state().state.stock_ui.axis, StockAxis::Z, "the fields read the document back");
}

/// A size that `SetStock` refuses changes nothing (#5284 review, blocker 1):
/// the reason shows, and the field has the stock's number again.
#[test]
fn a_refused_size_leaves_the_stock_and_the_field_alone() {
    let mut h = stock_page_with_cylinder();
    let steps = h.state().state.history.done_len();
    let field = |h: &H, act: &dyn Fn(&egui_kittest::Node<'_>)| act(&h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Diameter"));
    field(&h, &|n| n.focus());
    h.run();
    field(&h, &|n| n.type_text("0"));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
    let why = h.state().state.status.to_string();
    assert!(why.starts_with("stock not set: stock parameters must be finite and positive"), "{why}");
    assert!(h.query_by_label(&why).is_some(), "the page says the reason");
    assert_eq!(stock_def(&h), Some(StockShape::Cylinder { diameter: 40.0, height: 100.0 }));
    assert_eq!((h.state().state.history.done_len(), h.state().state.stock_ui.diameter), (steps, 40.0));
}

/// With no model there is nothing to be around: the page has the numbers of a
/// block, and a page that opens makes no stock.
#[test]
fn an_empty_document_gets_no_stock_from_an_open_page() {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 1000.0)).build_ui_state(frame, ShellUi::fresh());
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(3);
    assert!(h.query_by_role_and_label(egui::accesskit::Role::ComboBox, "Size").is_none(), "no model, no size mode");
    assert!(stock_def(&h).is_none() && !h.state().state.history.can_undo());
    // The walk of 22 Dec: the numbers are not a stock yet, and the page says so.
    let none = crate::egui_app::stock_page::NO_STOCK;
    assert!(h.query_by_label(none).is_some(), "the page says there is no stock yet");
    super::untouched_fields::type_digits(&mut h, "Length (X)", 0, "80");
    assert_eq!(stock_def(&h), Some(StockShape::Box { dx: 80.0, dy: 60.0, dz: 30.0 }), "a typed size is a stock");
    assert_eq!(h.state().state.history.done_len(), 1);
    h.run_steps(2);
    assert!(h.query_by_label(none).is_none(), "a stock is set: the line goes");
}

/// Custom starts from the turn that the stock has: choosing it turns nothing.
#[test]
fn custom_starts_from_the_turn_that_the_stock_has() {
    let mut h = stock_page_with_cylinder();
    h.get_by_label("Along X").click();
    h.run_steps(3);
    let laid = stock_rot(&h);
    assert!(same_turn(laid, x_turn()));
    h.get_by_label("Custom").click();
    h.run_steps(3);
    assert!(same_turn(stock_rot(&h), laid), "choosing Custom does not stand the stock up");
    h.run_steps(3);
    assert!(same_turn(stock_rot(&h), laid), "and the fields that open do not either");
    // The document moves under the page: the angle fields stay open.
    h.state_mut().state.doc_version += 1;
    h.run_steps(3);
    assert_eq!(h.state().state.stock_ui.axis, StockAxis::Custom, "Custom does not close under the hand");
}
