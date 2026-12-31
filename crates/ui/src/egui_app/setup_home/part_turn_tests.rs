//! The turn rows and the vise rows, by click and by typed number, against numbers
//! worked out by hand. The part and its stock are 100 x 60 x 30 about the origin.
//! Provenance: our own tests.

use egui::Vec2;
use egui_kittest::kittest::Queryable;

use camcraft_app::commands::vise_turn_place::part_lies;
use camcraft_app::commands::{CreateSetup, ImportModel, InsertVise, SetStock, VisePlacement};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::{fixture, model, seat_check, units::Unit, vise};

use crate::egui_app::suites::fixture_vise_tests::{page_of, type_in};
use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, State};

fn job() -> State {
    let mut state = State::new();
    let w = &state.world;
    state.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -30.0, 0.0), Point3::new(50.0, 30.0, 30.0))));
    state.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    state.history.execute(w, SetStock::new(w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, Location::default()).expect("stock"));
    state.doc_version += 1;
    state
}

fn vise(state: &mut State) -> String {
    let p = vise::size("125 mm").expect("125 mm").half_open();
    let cmd = InsertVise::new(&state.world, &p, Some("Setup1"), VisePlacement::FitStock).expect("fits");
    let name = cmd.name().to_owned();
    state.history.execute(&state.world, cmd);
    state.doc_version += 1;
    name
}

fn stands(st: &State, name: &str) -> (Point3, f64) {
    let e = model::find_by_name(&st.world, name).expect("there");
    (model::transform_of(&st.world, &e).expect("placed").pos, fixture::def_of(&st.world, &e).and_then(|d| d.vise).map_or(0.0, |v| v.opening))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn turn_rows(state: State) -> Harness<'static, State> {
    let draw = |ui: &mut egui::Ui, st: &mut State| {
        st.drain_actions();
        super::rows(ui, st, "Setup1");
    };
    let mut h = Harness::builder().with_size(Vec2::new(420.0, 200.0)).build_ui_state(draw, state);
    h.run_steps(3);
    h
}

/// Each click turns from where the part lies, and is one undo step.
#[test]
fn the_part_is_turned_and_turned_over_before_any_vise() {
    let mut h = turn_rows(job());
    let lies = |h: &Harness<'_, State>| part_lies(&h.state().world, "Setup1");
    assert_eq!(lies(&h), Some((false, 0)));
    for (button, want) in [("90\u{b0}", (false, 90)), ("270\u{b0}", (false, 270)), ("Turn over X", (true, 90)), ("0\u{b0}", (true, 0)), ("Turn over Y", (false, 180))] {
        h.get_by_label(button).click();
        h.run_steps(3);
        assert_eq!(lies(&h), Some(want), "after {button}: {}", *h.state().status);
        assert_eq!(h.query_by_label_contains("upside down").is_some(), want.0, "after {button}");
    }
    let top = h.state().history.top_id();
    h.get_by_label("180\u{b0}").click();
    h.run_steps(3);
    assert_eq!(h.state().history.top_id(), top, "a click on where it lies is no step");
    for want in [(true, 0), (true, 90), (false, 270), (false, 90), (false, 0)] {
        let st = h.state_mut();
        assert!(st.history.undo(&st.world));
        assert_eq!(part_lies(&st.world, "Setup1"), Some(want));
    }
}

/// A click closes the vise on the other sides; a stock that it cannot hold turned is
/// refused, and nothing moves.
#[test]
fn a_turn_takes_the_vise_with_it_or_is_refused() {
    let mut state = job();
    let name = vise(&mut state);
    let mut h = turn_rows(state);
    h.get_by_label("90\u{b0}").click();
    h.run_steps(3);
    let (at, open) = stands(h.state(), &name);
    assert!(near(at.y, 50.0) && near(open, 100.0) && near(at.z, 0.0), "{at:?} {open}");
    // Old and new, in the status line and on the item, until the next step or an undo.
    for words in [format!("{name}: jaws 60.000 to 100.000 mm"), "no parallels".to_owned(), "the stock stays".to_owned()] {
        assert!(h.state().status.contains(&words), "{words}: {}", *h.state().status);
    }
    assert!(h.state().holding_said(&name).is_some_and(|l| l.starts_with("jaws 60.000 to 100.000 mm")));
    let st = h.state_mut();
    assert!(st.history.undo(&st.world) && st.holding_said(&name).is_none(), "an undone turn says nothing");
    assert!(st.history.redo(&st.world));
    assert!(seat_check::findings(&h.state().world).is_empty());

    let mut state = job();
    let w = &state.world;
    state.history.execute(w, SetStock::new(w, StockShape::Box { dx: 180.0, dy: 60.0, dz: 30.0 }, Location::default()).expect("long"));
    let name = vise(&mut state);
    let top = state.history.top_id();
    let mut h = turn_rows(state);
    h.get_by_label("90\u{b0}").click();
    h.run_steps(3);
    assert!(h.state().status.contains("part not turned") && h.state().status.contains("cannot hold the new stock"), "{}", *h.state().status);
    assert_eq!((h.state().history.top_id(), stands(h.state(), &name).1), (top, 60.0));
}

/// "Above the jaws" typed in mm and in inch: the stock stays, the vise goes down by
/// what the parallels are high. Undo, and the height of the vise floor, take them out.
#[test]
fn a_height_typed_in_the_unit_of_the_document_raises_the_stock() {
    let jaw = vise::size("125 mm").expect("125 mm").half_open().jaw_height;
    for (unit, text, over) in [(Unit::Millimeters, "5", 5.0), (Unit::Inches, "0.25", 6.35)] {
        let mut state = job();
        state.run(CommandKind::SetUnits(unit));
        let name = vise(&mut state);
        let mut h = page_of(state, Some("Setup1"));
        let count = |h: &Harness<'_, State>| fixture::tagged(&h.state().world, Some("Setup1")).len();
        type_in(&mut h, "Above the jaws", 0, text);
        let high = jaw + over - 30.0;
        assert!(near(stands(h.state(), &name).0.z, -high), "{unit:?}: {:?} {}", stands(h.state(), &name), *h.state().status);
        assert_eq!(count(&h), 2);
        assert!(h.query_by_label_contains("On parallels of").is_some());
        let b = model::stock_world_aabb_for(&h.state().world, Some("Setup1")).expect("stock");
        assert!(near(b.min.z, 0.0), "the stock stays");
        assert!(h.query_by_label_contains("it lay on the vise floor").is_some(), "the item says what changed");
        // Another height changes the pair that is there.
        type_in(&mut h, "Above the jaws", 0, if unit == Unit::Inches { "0.5" } else { "12.7" });
        assert!(near(stands(h.state(), &name).0.z, -(jaw + 12.7 - 30.0)) && count(&h) == 2, "{unit:?}: {}", *h.state().status);
        let st = h.state_mut();
        assert!(st.history.undo(&st.world) && st.history.undo(&st.world));
        assert!(near(stands(st, &name).0.z, 0.0), "each number is one undo step");
        // Below the floor of the vise: refused, and the row says what stands.
        st.doc_version += 1;
        h.run_steps(3);
        type_in(&mut h, "Above the jaws", 0, "-40");
        assert!(h.state().status.contains("stock not raised"), "{}", *h.state().status);
        assert!(near(stands(h.state(), &name).0.z, 0.0) && count(&h) == 1);
    }
}

/// A look at the vise rows moves nothing, also where the stock has a size that no
/// shown number has: the field keeps the exact opening.
#[test]
fn a_look_at_the_vise_rows_writes_no_rounded_number() {
    for unit in [Unit::Millimeters, Unit::Inches] {
        let mut state = job();
        state.run(CommandKind::SetUnits(unit));
        let w = &state.world;
        let odd = StockShape::Cylinder { diameter: 53.719_53, height: 21.234_56 };
        state.history.execute(w, SetStock::new(w, odd, Location::default()).expect("a bar"));
        let name = vise(&mut state);
        let (top, open) = (state.history.top_id(), stands(&state, &name).1);
        let mut h = page_of(state, Some("Setup1"));
        for label in ["Jaw opening", "Above the jaws"] {
            let at = h.get_by_role_and_label(egui::accesskit::Role::SpinButton, label).rect().center();
            h.drag_at(at);
            h.drop_at(at);
            h.run_steps(2);
            h.key_press(egui::Key::Enter);
            h.run_steps(4);
        }
        assert_eq!((h.state().history.top_id(), stands(h.state(), &name).1), (top, open), "{unit:?}: {}", *h.state().status);
        assert!(h.query_by_label("Open to stock").is_none(), "it is closed on the bar");
    }
}

/// A still page reads the stock once: the machined stock of a later setup costs a
/// run of the simulation.
#[test]
fn a_still_page_reads_the_stock_once() {
    let mut state = job();
    let name = vise(&mut state);
    let mut h = page_of(state, Some("Setup1"));
    let reads = |h: &Harness<'_, State>| crate::egui_app::vise_facts::reads(h.state());
    let once = reads(&h);
    h.run_steps(10);
    assert_eq!(reads(&h), once);
    type_in(&mut h, "Jaw opening", 0, "70");
    assert!(reads(&h) > once && near(stands(h.state(), &name).1, 70.0), "a change is read");
}

/// A drag of a number moves nothing until the button is let go, and is one undo step.
#[test]
fn a_drag_of_the_height_is_one_undo_step() {
    let mut state = job();
    let name = vise(&mut state);
    let mut h = page_of(state, Some("Setup1"));
    type_in(&mut h, "Above the jaws", 0, "5");
    let (top, z) = (h.state().history.top_id(), stands(h.state(), &name).0.z);
    let from = h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Above the jaws").rect().center();
    h.drag_at(from);
    for i in 1..=6_u8 {
        h.hover_at(from + Vec2::new(f32::from(i) * 8.0, 0.0));
        h.run_steps(1);
    }
    assert_eq!((h.state().history.top_id(), stands(h.state(), &name).0.z), (top, z), "the button is down");
    h.drop_at(from + Vec2::new(48.0, 0.0));
    h.run_steps(4);
    assert!(stands(h.state(), &name).0.z < z - 1e-6, "{}", *h.state().status);
    let st = h.state_mut();
    assert!(st.history.undo(&st.world) && st.history.top_id() == top, "one step");
}

/// A command that leaves the document version is a change for the rows as well.
#[test]
fn a_command_without_a_new_version_is_read() {
    let mut state = job();
    let name = vise(&mut state);
    let of = |st: &State| crate::egui_app::vise_facts::of(st, &name, Some("Setup1")).and_then(|f| f.wide);
    assert!(of(&state).is_some_and(|o| near(o, 60.0)));
    let version = state.doc_version;
    // Its back side stays at the fixed jaw, Y 30.
    let to = Location { pos: Point3::new(0.0, -2.0, 0.0), ..Location::default() };
    let wide = SetStock::new(&state.world, StockShape::Box { dx: 100.0, dy: 64.0, dz: 30.0 }, to).expect("stock");
    state.history.execute(&state.world, wide);
    assert_eq!(state.doc_version, version);
    assert!(of(&state).is_some_and(|o| near(o, 64.0)), "{:?}", of(&state));
}

/// What the last move did stays on the row while that move is the newest step: an
/// undo takes the line away, and so does another edit.
#[test]
fn the_line_of_the_last_move_goes_with_the_move() {
    let mut state = job();
    let name = vise(&mut state);
    let raise = |st: &mut State, above: f64| st.run(CommandKind::Holding(crate::state::HoldingCmd::Raise { setup: Some("Setup1".into()), vise: name.clone(), above }));
    raise(&mut state, 5.0);
    assert!(state.holding_said(&name).is_some_and(|t| t.contains("5.000 mm over the jaws")), "{:?}", state.holding_said(&name));
    assert_eq!(state.holding_said("another vise"), None);
    assert!(state.history.undo(&state.world));
    assert_eq!(state.holding_said(&name), None, "undone");
    raise(&mut state, 5.0);
    state.run(CommandKind::AddSetup { carry: false });
    assert_eq!(state.holding_said(&name), None, "another edit is the newest step");
}

/// A number that the page gave stands before what the same frame queued: here the vise
/// is deleted, and the number is not lost on the way.
#[test]
fn a_typed_number_goes_before_the_rest_of_its_frame() {
    use crate::state::{HoldingEdit, HoldingField};
    let mut state = job();
    let name = vise(&mut state);
    state.holding.edit = Some(HoldingEdit { vise: name.clone(), setup: Some("Setup1".into()), field: HoldingField::Opening, value: 70.0 });
    state.pending.push_back(CommandKind::DeleteFixture(name));
    let draw = |ui: &mut egui::Ui, st: &mut State| super::super::super::vise_card::settle(ui, st, egui::Rect::EVERYTHING);
    let mut h = Harness::builder().with_size(Vec2::new(200.0, 100.0)).build_ui_state(draw, state);
    h.run_steps(2);
    let queue = &h.state().pending;
    assert!(matches!(queue.front(), Some(CommandKind::SetVise { params, .. }) if near(params.opening, 70.0)), "{queue:?}");
    assert!(queue.len() == 2 && matches!(queue.back(), Some(CommandKind::DeleteFixture(_))));
}
