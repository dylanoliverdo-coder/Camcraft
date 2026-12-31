//! A draft value that the page does not show for this machine and shape does
//! not go into the command: the clamp length of a lathe, the sides of a box
//! that the page folds into one field, and the angles of a preset turn.
//! Provenance: our own page law over the real shell.

use super::*;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::stock::StockShape;
use camcraft_app::{model, setup};

type H = Harness<'static, ShellUi>;

const MILL: &str = "Tormach 770MX";

fn page() -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 1000.0)).build_ui_state(frame, ShellUi::fresh());
    h.state_mut().state.ui_target = UiTarget::Stock;
    h.run_steps(3);
    h
}

fn load(h: &mut H, machine: &str) {
    h.state_mut().state.pending.push_back(CommandKind::LoadBuiltinMachine(machine.into()));
    h.run_steps(4);
}

fn import(h: &mut H) {
    let mesh = cube(Point3::ZERO, Point3::new(40.0, 40.0, 20.0));
    h.state_mut().state.land_import_for_test("part.stl".into(), camcraft_app::commands::ImportModel::from_mesh("part", mesh));
    h.run_steps(4);
}

fn send(h: &mut H, kind: CommandKind) {
    h.state_mut().state.pending.push_back(kind);
    h.run_steps(4);
}

fn stock(h: &H) -> Option<(StockShape, f64, f64)> {
    let w = &h.state().state.world;
    let active = setup::active(w);
    let shape = model::stock_def_of(w, &setup::stock_entity(w, active.as_deref())?)?;
    let b = model::stock_world_aabb_for(w, active.as_deref())?;
    Some((shape, b.min.z, b.max.z))
}

/// The cylinder that the page set: its height and its Z range.
#[track_caller]
fn assert_bar(h: &H, height: f64, z: (f64, f64)) {
    let (shape, lo, hi) = stock(h).expect("a stock");
    let StockShape::Cylinder { height: got, .. } = shape else { panic!("a cylinder: {shape:?}") };
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    assert!(near(got, height) && near(lo, z.0) && near(hi, z.1), "height {got}, Z {lo} to {hi}; wanted {height}, Z {} to {}", z.0, z.1);
}

/// A lathe with its proposed bar around a 40 x 40 x 20 part: the draft has
/// the 25 mm to clamp, and then the machine of the setup is a mill.
fn lathe_then_mill() -> H {
    let mut h = page();
    load(&mut h, "Lathe");
    import(&mut h);
    assert_eq!(h.state().state.stock_ui.fit_clamp, 25.0, "the lathe's clamp is in the draft");
    load(&mut h, MILL);
    assert!(h.query_by_label("Add to clamp").is_none(), "a mill page has no clamp field");
    h
}

/// Row A: the clamp of a lathe is not in a cylinder of a mill.
#[test]
fn a_cylinder_on_a_mill_has_no_clamp_of_the_lathe_before_it() {
    let mut h = lathe_then_mill();
    h.pick_choice("Stock shape", "Cylinder");
    assert!(h.query_by_label("Add to clamp").is_none());
    assert_bar(&h, 24.0, (-2.0, 22.0));
}

/// Row B: setup 1 on a lathe, setup 2 on a mill with a block; the page opens
/// on setup 1 and then on setup 2.
#[test]
fn a_mill_setup_after_a_lathe_setup_has_no_clamp() {
    let mut h = page();
    load(&mut h, "Lathe");
    import(&mut h);
    send(&mut h, CommandKind::AddSetup { carry: false });
    send(&mut h, CommandKind::ActivateSetup(Some("Setup2".into())));
    load(&mut h, MILL);
    send(&mut h, CommandKind::StockFitSides { sides: [2.0; 6] });
    send(&mut h, CommandKind::ActivateSetup(Some("Setup1".into())));
    assert_eq!(h.state().state.stock_ui.fit_clamp, 25.0, "setup 1 reads its bar");
    send(&mut h, CommandKind::ActivateSetup(Some("Setup2".into())));
    assert!(h.query_by_label("Add to clamp").is_none());
    h.pick_choice("Stock shape", "Cylinder");
    assert_bar(&h, 24.0, (-2.0, 22.0));
}

/// Row C: a typed room on a mill, with the clamp of the lathe still in the draft.
#[test]
fn a_typed_room_on_a_mill_bar_has_no_clamp() {
    let mut h = lathe_then_mill();
    h.pick_choice("Stock shape", "Cylinder");
    crate::egui_app::tests::untouched_fields::type_digits(&mut h, "Add all round", 0, "3");
    assert_bar(&h, 26.0, (-3.0, 23.0));
}

/// The lathe keeps its own clamp: the same bar on a lathe is 25 mm longer.
#[test]
fn a_bar_on_a_lathe_keeps_its_clamp() {
    let mut h = page();
    load(&mut h, "Lathe");
    import(&mut h);
    crate::egui_app::tests::untouched_fields::type_digits(&mut h, "Add all round", 0, "3");
    assert_bar(&h, 51.0, (-28.0, 23.0));
}

/// The four sides of a box fold into "Add sides" when each side is not on its
/// own. The sides of another setup, which stayed in the draft, are not used
/// for a stock that has no sides of its own yet.
#[test]
fn the_sides_of_another_setup_stay_out_of_a_folded_box() {
    let mut h = page();
    import(&mut h);
    send(&mut h, CommandKind::StockFitSides { sides: [1.0, 3.0, 0.0, 2.0, 0.5, 4.0] });
    h.get_by_label("Each side on its own").click();
    h.run_steps(3);
    assert!(!h.state().state.stock_ui.fit_per_side, "the sides are folded");
    send(&mut h, CommandKind::AddSetup { carry: false });
    send(&mut h, CommandKind::ActivateSetup(Some("Setup2".into())));
    send(&mut h, CommandKind::StockFit { margin: 2.0, shape: 1 });
    assert_eq!(h.state().state.stock_ui.fit_sides, [1.0, 1.0, 1.0, 1.0, 0.5, 4.0], "the draft folds the sides that setup 2 does not have");
    h.pick_choice("Size", "Around the model");
    h.pick_choice("Stock shape", "Box");
    let (shape, _, _) = stock(&h).expect("a stock");
    assert_eq!(shape, StockShape::Box { dx: 42.0, dy: 42.0, dz: 24.5 }, "the one field 'Add sides' shows 1 mm for each side");
}

/// The angles of a Custom turn are no part of a preset turn.
#[test]
fn the_angles_of_a_custom_turn_stay_out_of_a_preset() {
    let s = crate::state::StockUi {
        axis: camcraft_app::geometry::stock_axis::StockAxis::X,
        angles_deg: [10.0, 20.0, 30.0],
        ..Default::default()
    };
    assert_eq!(s.draft_rot(), camcraft_app::geometry::stock_axis::StockAxis::X.preset());
}


fn wcs_page_on_a_lathe() -> H {
    let mut h = page();
    load(&mut h, "Lathe");
    import(&mut h);
    h.state_mut().state.ui_target = UiTarget::Wcs;
    h.run_steps(3);
    h
}

/// The proposal is drawn without a step; its button is one step, and undo and
/// redo take it away and bring it back.
#[test]
fn the_button_of_the_proposed_zero_is_one_undo_step() {
    let mut h = wcs_page_on_a_lathe();
    let steps = h.state().state.history.done_len();
    assert!(h.query_by_label(crate::lathe_zero::USE).is_some(), "the proposal shows");
    h.run_steps(3);
    assert_eq!(h.state().state.history.done_len(), steps, "drawing it is no step");
    h.get_by_label(crate::lathe_zero::USE).click();
    h.run_steps(4);
    let placed = |h: &H| setup::wcs_entity(&h.state().state.world, setup::active(&h.state().state.world).as_deref()).is_some();
    assert!(placed(&h) && h.state().state.history.done_len() == steps + 1, "one step");
    send(&mut h, CommandKind::Undo);
    assert!(!placed(&h) && h.state().state.history.done_len() == steps, "undo takes it away");
    assert!(h.query_by_label(crate::lathe_zero::USE).is_some(), "and the proposal is back");
    send(&mut h, CommandKind::Redo);
    assert!(placed(&h), "redo places it again");
}
