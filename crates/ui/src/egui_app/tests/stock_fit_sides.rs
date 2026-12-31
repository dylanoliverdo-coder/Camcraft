//! #198: a box stock fitted by a separate allowance per side - the
//! command, its undo and refusal, and the Stock page's "Each side on its own" fields.
//! Provenance: our own page law.

use super::*;
use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::stock::StockShape;

fn stock_of(st: &State) -> (StockShape, [f64; 3]) {
    let name = camcraft_app::setup::stock_entity_name(&st.world, None);
    let e = model::find_by_name(&st.world, &name).expect("stock");
    let shape = model::stock_def_of(&st.world, &e).expect("stock shape");
    let p = model::transform_of(&st.world, &e).unwrap_or_default().pos;
    (shape, [p.x, p.y, p.z])
}

#[test]
fn a_box_is_fitted_by_each_sides_allowance_and_undoes() {
    let mut st = State::new();
    let block = cube(Point3::new(-10.0, -5.0, 0.0), Point3::new(30.0, 15.0, 12.0));
    st.history.execute(&st.world, ImportModel::from_mesh("block", block));
    st.doc_version += 1;
    st.pending.push_back(CommandKind::StockFitSides { sides: [1.0, 3.0, 0.0, 2.0, 0.5, 4.0] });
    st.drain_actions();
    assert_eq!(st.status, "stock fitted to models");
    let (shape, pos) = stock_of(&st);
    assert_eq!(shape, StockShape::Box { dx: 44.0, dy: 22.0, dz: 16.5 });
    assert_eq!(pos, [11.0, 6.0, -0.5], "each face stands its own allowance off the block");

    st.pending.push_back(CommandKind::StockFitSides { sides: [1.0, 1.0, -1.0, 1.0, 1.0, 1.0] });
    st.drain_actions();
    assert!(st.status.contains("must be zero or more"), "{}", st.status);
    assert_eq!(stock_of(&st).0, StockShape::Box { dx: 44.0, dy: 22.0, dz: 16.5 }, "a refusal changes nothing");

    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    let name = camcraft_app::setup::stock_entity_name(&st.world, None);
    assert!(model::find_by_name(&st.world, &name).is_none(), "undo takes the fitted stock away");
}

#[test]
fn the_stock_page_offers_per_side_fields_for_a_box() {
    let mut harness = shell_harness();
    harness.state_mut().state.ui_target = UiTarget::Stock;
    harness.run();
    assert!(harness.query_by_label("Add -X").is_none(), "one room for the four sides by default");
    harness.get_by_label("Each side on its own").scroll_to_me();
    harness.run();
    harness.get_by_label("Each side on its own").click();
    harness.run();
    assert!(harness.state().state.stock_ui.fit_per_side);
    for name in ["-X", "+X", "-Y", "+Y", "bottom", "top"] {
        assert!(harness.query_by_label(&format!("Add {name}")).is_some(), "{name} field");
    }
}

const SIDES: [f64; 6] = [1.0, 3.0, 0.0, 2.0, 0.5, 4.0];
const LINE: &str = "The four sides differ: -X 1.000, +X 3.000, -Y 0.000, +Y 2.000 mm. A number in \"Add sides\" makes them equal.";

/// The Stock page of a 40 x 20 x 12 block with four different sides, with one
/// field for them.
fn folded() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1000.0)).build_ui_state(frame, ShellUi::fresh());
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(3);
    let block = cube(Point3::new(-10.0, -5.0, 0.0), Point3::new(30.0, 15.0, 12.0));
    h.state_mut().state.land_import_for_test("block".into(), ImportModel::from_mesh("block", block));
    h.state_mut().state.pending.push_back(CommandKind::StockFitSides { sides: SIDES });
    h.run_steps(4);
    assert!(h.query_by_label(LINE).is_none(), "six fields say the sides themselves");
    h.get_by_label("Each side on its own").click();
    h.run_steps(3);
    h
}

#[track_caller]
fn assert_stock(h: &Harness<'static, ShellUi>, dims: [f64; 3]) {
    let [dx, dy, dz] = dims;
    assert_eq!(stock_of(&h.state().state).0, StockShape::Box { dx, dy, dz });
}

/// One field cannot say four different sides: the page says them beside it,
/// and nothing changes the stock before a number is typed there.
#[test]
fn a_folded_box_says_its_four_sides_until_one_number_is_typed() {
    let mut h = folded();
    assert!(h.query_by_label(LINE).is_some(), "after the tick goes");
    assert_stock(&h, [44.0, 22.0, 16.5]);
    super::untouched_fields::type_digits(&mut h, "Add top", 0, "5");
    assert!(!h.state().state.stock_ui.fit_per_side, "the choice is the user's");
    assert!(h.query_by_label(LINE).is_some(), "Add top leaves the sides as they are");
    assert_stock(&h, [44.0, 22.0, 17.5]);
    super::untouched_fields::type_digits(&mut h, "Add sides", 0, "6");
    assert!(h.query_by_label_contains("The four sides differ").is_none(), "they are equal now");
    assert_stock(&h, [52.0, 32.0, 17.5]);
}

/// The field shows the first of the four: that number, typed, counts too.
#[test]
fn the_shown_number_typed_again_makes_the_four_sides_equal() {
    let mut h = folded();
    let steps = h.state().state.history.done_len();
    super::untouched_fields::type_digits(&mut h, "Add sides", 0, "1");
    assert_stock(&h, [42.0, 22.0, 16.5]);
    assert_eq!(h.state().state.history.done_len(), steps + 1, "one step");
    assert!(h.query_by_label_contains("The four sides differ").is_none());
}

/// Sides that change under the page open their six fields again.
#[test]
fn other_sides_from_a_command_open_the_six_fields() {
    let mut h = folded();
    h.state_mut().state.pending.push_back(CommandKind::StockFitSides { sides: [2.0, 5.0, 2.0, 2.0, 0.5, 4.0] });
    h.run_steps(4);
    assert!(h.state().state.stock_ui.fit_per_side);
    assert!(h.query_by_label("Add +X").is_some());
}
