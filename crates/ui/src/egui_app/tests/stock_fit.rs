//! Structural pins for stock fitting and draft feedback (#1683).

use egui_kittest::kittest::NodeT;

use super::*;

fn disabled(h: &Harness<'static, ShellUi>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

/// #1683, flow slice 6: the room fields follow the shape, each shape choice
/// is the stock at once, and Delete still deletes it.
#[test]
fn the_room_fields_follow_the_selected_shape() {
    use camcraft_app::stock::StockShape;
    let mut h = shell_harness();
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(2);
    let def = |h: &Harness<'static, ShellUi>| {
        let w = &h.state().state.world;
        camcraft_app::setup::stock_entity(w, camcraft_app::setup::active(w).as_deref()).and_then(|e| model::stock_def_of(w, &e))
    };
    assert!(h.query_by_label("Add sides").is_some(), "a box has a room on its sides, its top and its bottom");
    h.pick_choice("Stock shape", "Cylinder");
    h.run_steps(2);
    assert!(h.query_by_label("Add all round").is_some() && h.query_by_label("Add sides").is_none());
    assert!(matches!(def(&h), Some(StockShape::Cylinder { height, .. }) if (height - 34.0).abs() < 1e-6), "{:?}", def(&h));
    h.pick_choice("Stock shape", "From model");
    h.run_steps(2);
    assert!(h.query_by_label("Add all round").is_none(), "a model's own shape has no room");
    assert_eq!(def(&h), Some(StockShape::FromModel { source: "Block".into() }));
    assert!(!disabled(&h, "Delete stock"));
    h.get_by_label("Delete stock").scroll_to_me();
    h.run();
    h.get_by_label("Delete stock").click();
    h.run_steps(2);
    assert!(def(&h).is_none(), "Delete still deletes stock");
    // #8276: the draft is a box again. A new cylinder reads back as a fixed
    // size, so the room is chosen before the box.
    h.pick_choice("Stock shape", "Cylinder");
    h.run_steps(2);
    h.pick_choice("Size", "Around the model");
    h.pick_choice("Stock shape", "Box");
    h.run_steps(2);
    assert!(h.query_by_label("Add sides").is_some());
    assert_eq!(def(&h), Some(StockShape::Box { dx: 64.0, dy: 64.0, dz: 34.0 }), "a chosen shape is a stock again");
}

/// Flow slice 6: a typed room is one undo step, and the block under it is the
/// model with that room. A typed 5 reads back 5.
#[test]
fn a_typed_room_is_one_undo_step() {
    let mut h = shell_harness();
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(2);
    let steps = h.state().state.history.done_len();
    super::untouched_fields::type_digits(&mut h, "Add top", 0, "5");
    assert_eq!(h.state().state.history.done_len(), steps + 1);
    assert!(h.query_by_label("= 64.000 × 64.000 × 37.000 mm").is_some(), "2 + 30 + 5");
    super::untouched_fields::type_digits(&mut h, "Add sides", 0, "0.5");
    assert!(h.query_by_label("= 61.000 × 61.000 × 37.000 mm").is_some(), "the four sides move together");
    h.state_mut().state.run(CommandKind::Undo);
    h.state_mut().state.run(CommandKind::Undo);
    h.run_steps(3);
    assert!(h.query_by_label("= 64.000 × 64.000 × 34.000 mm").is_some());
    assert_eq!(h.state().state.history.done_len(), steps);
}

/// #198: each side can have its own room; the choice alone changes nothing.
#[test]
fn each_side_can_have_its_own_room() {
    let mut h = shell_harness();
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(2);
    let steps = h.state().state.history.done_len();
    h.get_by_label("Each side on its own").click();
    h.run_steps(3);
    assert_eq!(h.state().state.history.done_len(), steps, "the choice is no edit");
    super::untouched_fields::type_digits(&mut h, "Add +X", 0, "10");
    assert_eq!(h.state().state.stock_ui.fit_sides, [2.0, 10.0, 2.0, 2.0, 2.0, 2.0]);
    assert!(h.query_by_label("= 72.000 × 64.000 × 34.000 mm").is_some());
    assert_eq!(h.state().state.history.done_len(), steps + 1);
}

/// A drag of a field is one undo step: the stock lands at the release.
#[test]
fn a_drag_of_a_room_field_is_one_undo_step() {
    let mut h = shell_harness();
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(2);
    let steps = h.state().state.history.done_len();
    let at = h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Add top").rect().center();
    set_pos(&mut h, at);
    button_at(&mut h, egui::PointerButton::Primary, at, true);
    for k in 1..=6 {
        set_pos(&mut h, at + egui::vec2(8.0 * k as f32, 0.0));
        assert_eq!(h.state().state.history.done_len(), steps, "nothing lands while the pointer is down");
    }
    button_at(&mut h, egui::PointerButton::Primary, at + egui::vec2(48.0, 0.0), false);
    h.run_steps(3);
    assert!(h.state().state.stock_ui.fit_sides[5] > 2.0, "the drag moved the room: {:?}", h.state().state.stock_ui.fit_sides);
    assert_eq!(h.state().state.history.done_len(), steps + 1);
}

/// The page reads a stock as what it is: a box around the model with its
/// rooms, each other stock as a fixed size. The mode is the user's after that.
#[test]
fn a_stock_that_cuts_the_model_reads_as_a_fixed_size() {
    let mut h = shell_harness();
    {
        let st = &mut h.state_mut().state;
        let shape = camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 };
        st.pending.push_back(CommandKind::SetStock { shape, pos: [0.0; 3], yaw_deg: 0.0 });
        st.drain_actions();
        st.ui_target = UiTarget::Stock;
    }
    h.run_steps(3);
    assert!(h.state().state.stock_ui.fixed);
    let steps = h.state().state.history.done_len();
    super::untouched_fields::type_digits(&mut h, "Length (X)", 0, "100");
    assert_eq!(h.state().state.history.done_len(), steps + 1);
    assert!(h.query_by_label("Length (X)").is_some(), "the numbers of the block stay on the page");
}

/// Flow slice 6: a proposed stock says so, and its row in the Issues card stops
/// the post. "Use this stock" takes it as it is, one step.
#[test]
fn a_proposed_stock_waits_for_the_user() {
    use crate::egui_app::issues_card::rows::{Fix, collect};
    use crate::egui_app::stock_page::{PROPOSED, USE_STOCK};
    use camcraft_app::geometry::{Point3, cube};
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::fresh());
    {
        let st = &mut h.state_mut().state;
        let mesh = cube(Point3::ZERO, Point3::new(50.0, 40.0, 20.0));
        st.land_import_for_test("part.stl".into(), camcraft_app::commands::ImportModel::from_mesh("part", mesh));
        assert!(st.status.ends_with(" - stock proposed around the model"), "{}", *st.status);
        assert_eq!(st.history.done_len(), 1, "the import and the stock are one step");
    }
    let row = |h: &Harness<'static, ShellUi>| collect(&h.state().state).into_iter().find(|r| matches!(r.fix, Fix::CheckStock(_)));
    let issue = row(&h).expect("an Issues row");
    assert!(issue.level == crate::egui_app::issues_card::rows::Level::Failed && issue.say.stops && issue.cause.starts_with("Setup1: the stock is proposed"), "{issue:?}");
    crate::egui_app::issues_card::apply(&mut h.state_mut().state, issue.fix);
    h.run_steps(3);
    assert!(h.query_by_label(PROPOSED).is_some());
    h.get_by_label(USE_STOCK).click();
    h.run_steps(4);
    assert!(h.query_by_label(PROPOSED).is_none() && row(&h).is_none());
    assert!(h.query_by_label("= 54.000 × 44.000 × 24.000 mm").is_some(), "the same block");
    h.state_mut().state.run(CommandKind::Undo);
    h.run_steps(3);
    assert!(h.query_by_label(PROPOSED).is_some(), "undo asks again");
    // A typed size states the stock too.
    super::untouched_fields::type_digits(&mut h, "Add top", 0, "1");
    assert!(h.query_by_label(PROPOSED).is_none());
}

/// #1683: changing the draft shape retires an actual fit refusal.
#[test]
fn stock_shape_change_clears_the_fit_refusal() {
    let mut h = shell_harness();
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(2);
    h.pick_choice("Stock shape", "From model");
    h.run_steps(2);
    h.state_mut().state.pending.push_back(CommandKind::StockFit { margin: 2.0, shape: 2 });
    h.run_steps(2);
    let refusal = "from-model stock follows its source: choose Box or Cylinder to fit";
    assert_eq!(h.state().state.error_for(crate::state::ErrorScope::Setup), Some(refusal));
    assert!(h.query_by_label(refusal).is_some(), "the command refusal is visible");
    h.pick_choice("Stock shape", "Box");
    h.run_steps(2);
    assert_eq!(h.state().state.stock_ui.shape, 0);
    assert!(h.state().state.error_for(crate::state::ErrorScope::Setup).is_none(), "the old fit refusal retires");
    assert!(h.query_by_label(refusal).is_none(), "the page no longer shows the old refusal");
    assert_ne!(h.state().state.status, refusal, "the status strip retires the refusal too");
}

/// A shape choice that sets no stock (no model to take it from) leaves the
/// refusal of another page intact.
#[test]
fn stock_shape_change_preserves_operation_feedback() {
    use crate::state::ErrorScope;
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(2);
    let message = "operation generation refused";
    h.state_mut().state.feedback = Some((ErrorScope::Operation, message.into()));
    *h.state_mut().state.status = message.into();
    h.state_mut().state.feedback_at = Some([1.0, 2.0, 3.0]);
    h.pick_choice("Stock shape", "From model");
    h.run_steps(2);
    let state = &h.state().state;
    assert_eq!(state.stock_ui.shape, 2);
    assert_eq!(state.error_for(ErrorScope::Operation), Some(message));
    assert_eq!(state.status, message);
    assert_eq!(state.feedback_at, Some([1.0, 2.0, 3.0]));
}

/// The status line says what the shape choice did, never the old refusal.
#[test]
fn stock_shape_change_says_the_new_stock() {
    use crate::state::ErrorScope;
    let mut h = shell_harness();
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(2);
    h.pick_choice("Stock shape", "From model");
    h.run_steps(2);
    h.state_mut().state.pending.push_back(CommandKind::StockFit { margin: 2.0, shape: 2 });
    h.run_steps(2);
    assert!(h.state().state.error_for(ErrorScope::Setup).is_some());
    h.pick_choice("Stock shape", "Box");
    h.run_steps(2);
    let state = &h.state().state;
    assert_eq!(state.stock_ui.shape, 0);
    assert!(state.error_for(ErrorScope::Setup).is_none());
    assert_eq!(state.status, "stock set");
}
