//! Only a real change of the stock, a typed value or the button states a
//! proposed stock; opening or switching a control never does. A model that is
//! picked as the stock keeps its own place, a turned bar keeps its clamp, a
//! collapsed side field leaves the other sides alone, and a refused first
//! size does not stay in the draft.
//! Provenance: our own page law over the real shell.

use super::*;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::{model, setup, stock_proposal};
use crate::state::StockEdit;

type H = Harness<'static, ShellUi>;

fn page_of(shell: ShellUi) -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1000.0)).build_ui_state(frame, shell);
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.state_mut().state.setup_groups.all_more = true; // the place and the turn are behind "Advanced"
    h.run_steps(3);
    h
}

fn import(h: &mut H, hi: [f64; 3]) {
    let mesh = cube(Point3::ZERO, Point3::new(hi[0], hi[1], hi[2]));
    h.state_mut().state.land_import_for_test("part.stl".into(), camcraft_app::commands::ImportModel::from_mesh("part", mesh));
    h.run_steps(4);
}

fn proposed_page() -> H {
    let mut h = page_of(ShellUi::fresh());
    import(&mut h, [20.0, 10.0, 5.0]);
    assert!(is_proposed(&h));
    h
}

fn is_proposed(h: &H) -> bool {
    let w = &h.state().state.world;
    stock_proposal::of_setup(w, setup::active(w).as_deref())
}

fn stock_box(h: &H) -> Option<camcraft_app::geometry::Aabb> {
    let w = &h.state().state.world;
    model::stock_world_aabb_for(w, setup::active(w).as_deref())
}

fn stock_shape(h: &H) -> Option<camcraft_app::stock::StockShape> {
    let w = &h.state().state.world;
    let e = setup::stock_entity(w, setup::active(w).as_deref())?;
    model::stock_def_of(w, &e)
}

#[test]
fn looking_at_a_control_does_not_state_the_proposal() {
    let mut h = proposed_page();
    h.get_by_label("Position and rotation").click();
    h.run_steps(3);
    h.get_by_label("Custom").click();
    h.run_steps(3);
    assert!(is_proposed(&h), "Custom with no angle typed");
    h.pick_choice("Size", "Fixed size");
    h.run_steps(2);
    h.pick_choice("Size", "Around the model");
    h.run_steps(2);
    assert!(is_proposed(&h), "to Fixed size and back");
    for edit in [StockEdit::Fit, StockEdit::Pose] {
        h.state_mut().state.stock_ui.edit = Some(edit);
        h.run_steps(3);
        assert!(is_proposed(&h), "{edit:?} of the same stock");
    }
}

#[test]
fn a_typed_value_that_equals_the_proposal_states_it() {
    let mut h = proposed_page();
    let steps = h.state().state.history.done_len();
    crate::egui_app::tests::untouched_fields::type_digits(&mut h, "Add sides", 0, "2");
    assert!(!is_proposed(&h), "the user typed the size: it is stated");
    assert_eq!(h.state().state.history.done_len(), steps + 1, "one step");
}

#[test]
fn the_default_block_can_be_created_by_typing_its_numbers() {
    let mut h = page_of(ShellUi::fresh());
    assert!(stock_box(&h).is_none());
    crate::egui_app::tests::untouched_fields::type_digits(&mut h, "Length (X)", 0, "60");
    assert!(stock_box(&h).is_some(), "60 x 60 x 30 is the displayed default");
}

#[test]
fn a_refused_first_size_does_not_stay_in_the_draft() {
    let mut h = page_of(ShellUi::fresh());
    h.state_mut().state.stock_ui.dx = 0.0;
    h.state_mut().state.stock_ui.edit = Some(StockEdit::Pose);
    h.run_steps(4);
    assert!(stock_box(&h).is_none());
    assert!(h.state().state.stock_ui.dx > 0.0, "the refused 0 went back: {}", h.state().state.stock_ui.dx);
    crate::egui_app::tests::untouched_fields::type_digits(&mut h, "Width (Y)", 0, "50");
    assert!(stock_box(&h).is_some(), "the next valid number creates the stock");
}

#[test]
fn a_model_that_is_picked_as_the_stock_keeps_its_own_place() {
    let mut h = proposed_page();
    h.get_by_label("From model").click();
    h.run_steps(4);
    let b = stock_box(&h).expect("a stock");
    let near = |a: f64, c: f64| (a - c).abs() < 1e-6;
    assert!(
        near(b.min.x, 0.0) && near(b.min.y, 0.0) && near(b.min.z, 0.0) && near(b.max.x, 20.0) && near(b.max.y, 10.0) && near(b.max.z, 5.0),
        "{b:?}"
    );
}

#[test]
fn turning_the_axis_of_a_bar_and_back_keeps_the_clamp() {
    let mut h = page_of(ShellUi::fresh());
    h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine("Lathe".into()));
    h.run_steps(3);
    import(&mut h, [20.0, 20.0, 40.0]);
    let before = stock_shape(&h).expect("a bar");
    assert!(matches!(before, camcraft_app::stock::StockShape::Cylinder { .. }), "{before:?}");
    h.get_by_label("Position and rotation").click();
    h.run_steps(3);
    h.get_by_label("Along X").click();
    h.run_steps(4);
    h.get_by_label("Along Z").click();
    h.run_steps(4);
    assert_eq!(stock_shape(&h), Some(before), "the 25 mm to clamp are still there");
}

#[test]
fn editing_the_top_leaves_unequal_sides_alone() {
    let mut h = page_of(ShellUi::fresh());
    let mesh = cube(Point3::new(-10.0, -5.0, 0.0), Point3::new(30.0, 15.0, 12.0));
    h.state_mut().state.land_import_for_test("block".into(), camcraft_app::commands::ImportModel::from_mesh("block", mesh));
    h.state_mut().state.pending.push_back(CommandKind::StockFitSides { sides: [1.0, 3.0, 0.0, 2.0, 0.5, 4.0] });
    h.run_steps(4);
    let before = stock_box(&h).expect("a stock");
    h.get_by_label("Each side on its own").click();
    h.run_steps(3);
    crate::egui_app::tests::untouched_fields::type_digits(&mut h, "Add top", 0, "5");
    let after = stock_box(&h).expect("a stock");
    assert!(
        (after.min.x - before.min.x).abs() < 1e-9 && (after.max.x - before.max.x).abs() < 1e-9 && (after.min.y - before.min.y).abs() < 1e-9 && (after.max.y - before.max.y).abs() < 1e-9,
        "only Z changed: {before:?} then {after:?}"
    );
}

#[test]
fn a_small_turn_of_the_work_zero_counts_as_an_edit() {
    let mut h = page_of(ShellUi::seeded());
    h.state_mut().state.ui_target = UiTarget::Wcs;
    h.run_steps(3);
    assert!(!crate::egui_app::wcs_footer::pending(&h.state().state));
    h.state_mut().state.wcs_ui.yaw_deg = 0.005;
    assert!(crate::egui_app::wcs_footer::pending(&h.state().state), "0.005 degrees is a turn");
}

/// A value that is still under the caret when the window is closed is not
/// lost: the field lands first, the document is dirty, and Quit asks.
#[test]
fn a_value_under_the_caret_lands_before_a_quit_judges_the_document() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;
    let mut h = page_of(ShellUi::seeded());
    h.state_mut().state.ui_target = UiTarget::Wcs;
    h.run_steps(3);
    h.state_mut().state.history.mark_clean();
    assert!(!h.state().state.history.is_dirty(), "a clean document");
    let field = |h: &H| h.query_all_by_role_and_label(Role::SpinButton, "X origin").next().is_some_and(|n| n.is_focused());
    h.query_all_by_role_and_label(Role::SpinButton, "X origin").next().expect("the field").click();
    h.run();
    if !field(&h) {
        h.query_all_by_role_and_label(Role::SpinButton, "X origin").next().expect("the field").focus();
        h.run();
    }
    h.query_all_by_role_and_label(Role::SpinButton, "X origin").next().expect("the field").type_text("7");
    h.run_steps(2);
    h.state_mut().state.pending.push_back(CommandKind::Quit);
    h.run_steps(8);
    assert!(!h.state().state.request_quit, "the document holds an edit: Quit does not close it unasked");
    assert!(h.state().state.unsaved_prompt.is_some(), "the user is asked");
}

fn near_box(b: &camcraft_app::geometry::Aabb, lo: [f64; 3], hi: [f64; 3]) -> bool {
    let n = |a: f64, c: f64| (a - c).abs() < 1e-6;
    n(b.min.x, lo[0]) && n(b.min.y, lo[1]) && n(b.min.z, lo[2]) && n(b.max.x, hi[0]) && n(b.max.y, hi[1]) && n(b.max.z, hi[2])
}

/// Siblings of the place of a stock from a model: the second model is the
/// source that the page picks, so its place is the stock's place.
#[test]
fn a_second_model_as_the_stock_stands_where_it_stands() {
    let mut h = proposed_page();
    let mesh = cube(Point3::new(100.0, 0.0, 0.0), Point3::new(120.0, 10.0, 5.0));
    h.state_mut().state.land_import_for_test("z.stl".into(), camcraft_app::commands::ImportModel::from_mesh("z", mesh));
    h.run_steps(4);
    h.get_by_label("From model").click();
    h.run_steps(4);
    let b = stock_box(&h).expect("a stock");
    assert!(near_box(&b, [100.0, 0.0, 0.0], [120.0, 10.0, 5.0]), "{b:?}");
}

/// A lathe proposes a bar; the model that replaces it is still where it is.
#[test]
fn a_model_as_the_stock_of_a_lathe_setup_stands_where_it_stands() {
    let mut h = page_of(ShellUi::fresh());
    h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine("Lathe".into()));
    h.run_steps(3);
    import(&mut h, [20.0, 20.0, 40.0]);
    assert!(matches!(stock_shape(&h), Some(camcraft_app::stock::StockShape::Cylinder { .. })));
    h.get_by_label("From model").click();
    h.run_steps(4);
    let b = stock_box(&h).expect("a stock");
    assert!(near_box(&b, [0.0, 0.0, 0.0], [20.0, 20.0, 40.0]), "{b:?}");
}

/// A stated box that the user put somewhere on purpose keeps its place when
/// the shape becomes From model: the rule of `SetStock` for a place that is not
/// the identity stands.
#[test]
fn a_stated_box_that_was_moved_on_purpose_keeps_its_place_for_from_model() {
    let mut h = proposed_page();
    let box30 = camcraft_app::stock::StockShape::Box { dx: 30.0, dy: 30.0, dz: 10.0 };
    h.state_mut().state.pending.push_back(CommandKind::SetStockPose { shape: box30, pos: [100.0, 0.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0] });
    h.run_steps(4);
    assert!(!is_proposed(&h));
    h.get_by_label("From model").click();
    h.run_steps(4);
    let b = stock_box(&h).expect("a stock");
    assert!((b.min.x - 100.0).abs() < 1e-6, "the user's place stands: {b:?}");
}
