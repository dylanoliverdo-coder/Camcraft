//! The rows of a vise say what the seat check finds, and no good word against it. Each
//! message of a step names each fixture that moved, and the advice of the vise dialog is
//! the result of its button. A part and a stock 100 x 60 x 30 about the origin.
//! Provenance: our own tests.

use egui::Vec2;
use egui_kittest::kittest::Queryable;

use camcraft_app::commands::{AlignPartToSetup, CreateSetup, History, ImportModel, InsertVise, MoveFixture, SetStock, VisePlacement};
use camcraft_app::geometry::{Point3, cube, quat_from_axis_angle};
use camcraft_app::schema::Location;
use camcraft_app::setup_turn::TurnPivot;
use camcraft_app::stock::StockShape;
use camcraft_app::vise::{self, ViseParams, ViseStyle};
use camcraft_app::{fixture, model};

use super::{ABOVE, JAW_OPENING, NOT_JUDGED, PARALLELS};
use crate::egui_app::fixture_library_dialog::window;
use crate::egui_app::suites::fixture_vise_tests::page_of;
use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, FixtureLibDialog, HoldingCmd, State};

#[path = "vise_dialog_tests.rs"]
mod dialog_says;

fn job(setup: bool, (dx, dy): (f64, f64)) -> State {
    let mut st = State::new();
    st.history = History::default();
    let w = &st.world;
    st.history.execute(w, ImportModel::from_mesh("part", cube(Point3::new(-0.5 * dx, -0.5 * dy, 0.0), Point3::new(0.5 * dx, 0.5 * dy, 30.0))));
    if setup {
        st.history.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    }
    st.history.execute(w, SetStock::new(w, StockShape::Box { dx, dy, dz: 30.0 }, Location::default()).expect("stock"));
    st.doc_version += 1;
    st
}

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), ..Location::default() }
}

fn place(st: &mut State, p: &ViseParams, setup: Option<&str>, to: VisePlacement) -> String {
    let cmd = InsertVise::new(&st.world, p, setup, to).expect("a vise");
    let name = cmd.name().to_owned();
    st.history.execute(&st.world, cmd);
    st.doc_version += 1;
    name
}

fn put(st: &mut State, name: &str, to: Location) {
    st.history.execute(&st.world, MoveFixture::new(&st.world, name, to).expect("a place"));
    st.doc_version += 1;
}

fn listed(size: &str) -> ViseParams {
    vise::size(size).expect("listed").half_open()
}

/// Jaws with a step 3 mm high.
fn stepped() -> ViseParams {
    let mut p = vise::presets().map(|s| s.half_open()).find(|p| matches!(p.style, ViseStyle::SelfCentering(_)) && p.max_opening >= 100.0).expect("self-centering");
    if let ViseStyle::SelfCentering(sc) = &mut p.style {
        (sc.lip_height, sc.lip_depth, sc.grip_depth, sc.grip_width) = (0.0, 0.0, 3.0, 1.5);
    }
    p
}

const GOOD: [&str; 5] = ["automatic", "Grips", "On the step of the jaws", "on the floor", "On parallels of"];

/// The good words that the page has.
fn good(h: &Harness<'_, State>) -> Vec<&'static str> {
    GOOD.into_iter().filter(|w| h.query_by_label_contains(w).is_some()).collect()
}

#[test]
fn no_good_word_on_a_vise_that_the_check_finds_wrong() {
    let mut st = job(true, (100.0, 60.0));
    let v = place(&mut st, &stepped(), Some("Setup1"), VisePlacement::FitStock);
    let mut h = page_of(st, Some("Setup1"));
    assert_eq!(good(&h), ["automatic", "Grips", "On the step of the jaws"]);
    assert!(h.query_by_label_contains("Grips 3.000 mm of stock").is_some(), "the grip of the step");
    // Slid along the stock until nothing is in it.
    put(h.state_mut(), &v, at(500.0, 0.0, 0.0));
    h.run_steps(4);
    assert!(good(&h).is_empty(), "{:?}", good(&h));
    assert!(h.query_by_label_contains("wide between the jaws").is_none(), "no stock is there to have a width");

    let mut st = job(true, (100.0, 60.0));
    let v = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    st.run(CommandKind::Holding(HoldingCmd::Raise { setup: Some("Setup1".into()), vise: v.clone(), above: 5.0 }));
    let bars = fixture::tagged(&st.world, Some("Setup1")).into_iter().map(|(n, _)| n).find(|n| *n != v).expect("a pair");
    assert!(st.status.contains(&format!("moved: {bars}, {v}")), "{}", *st.status);
    let mut h = page_of(st, Some("Setup1"));
    assert_eq!(good(&h), ["automatic", "Grips", "On parallels of"]);
    let z = model::transform_of(&h.state().world, &model::find_by_name(&h.state().world, &bars).expect("there")).expect("placed").pos.z;
    put(h.state_mut(), &bars, at(0.0, 0.0, z - 2.0));
    h.run_steps(4);
    assert!(good(&h).is_empty(), "the pair is 2 mm too low: {:?}", good(&h));
    assert!(h.query_by_label_contains(NOT_JUDGED).is_none(), "the check has its own words");
    assert!(h.query_by_label_contains("2.000 mm").is_some(), "and the page says so");
}

/// 0.002 degrees about X: the two rows that say how the part lies show it.
#[test]
fn a_small_tilt_is_on_the_rows() {
    let mut st = job(true, (100.0, 60.0));
    let v = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    st.history.execute(&st.world, AlignPartToSetup::turn(&st.world, "Setup1", [0.002, 0.0, 0.0], TurnPivot::PartCentre).expect("tilted"));
    st.doc_version += 1;
    assert_eq!(crate::egui_app::setup_home::part_turn::words(&st, "Setup1"), "turned X 0.002\u{b0}, Y 0\u{b0}, Z 0\u{b0}");
    put(&mut st, &v, Location { rot: quat_from_axis_angle(0, 0.002_f64.to_radians()), ..at(0.0, 30.0, 0.0) });
    let h = page_of(st, Some("Setup1"));
    assert!(h.query_by_label_contains("turned X 0.002\u{b0}").is_some());
    assert!(h.query_by_label_contains("roll 0.002\u{b0}").is_some(), "the vise is tilted, and its place says so");
}

fn dialog(st: State, setup: &str, size: &str, yaw: f64) -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 1000.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            window(ui.ctx(), st);
        },
        st,
    );
    let st = h.state_mut();
    st.open_vise_dialog(setup.into());
    let k = vise::presets().position(|s| s.label == size).expect("a size");
    let Some(FixtureLibDialog::Vise(d)) = st.fixture_lib.as_mut() else { panic!("open") };
    d.pick(k);
    d.yaw_deg = yaw;
    h.run();
    h.run();
    h
}

/// The four quarters: the words are where the button puts the vise.
#[test]
fn the_advice_says_where_the_button_puts_the_vise() {
    for (size, yaw, words) in [
        ((80.0, 180.0), 0.0, "jaws along X and the fixed jaw at the back"),
        ((180.0, 80.0), 90.0, "jaws along Y and the fixed jaw on the left"),
        ((80.0, 180.0), 180.0, "jaws along X and the fixed jaw at the front"),
        ((180.0, 80.0), 270.0, "jaws along Y and the fixed jaw on the right"),
    ] {
        let mut h = dialog(job(true, size), "Setup1", "125 mm", yaw);
        assert!(h.query_by_label_contains(words).is_some(), "{yaw}");
        h.get_by_label("Turn the part 90\u{b0} and place").click();
        h.run();
        h.run();
        let st = h.state();
        let (_, e) = fixture::tagged(&st.world, Some("Setup1")).remove(0);
        let to = model::transform_of(&st.world, &e).expect("placed").pos;
        // The fixed jaw is at the side of the stock, 40 from its middle.
        let want = match yaw as i32 {
            0 => (0.0, 40.0),
            90 => (-40.0, 0.0),
            180 => (0.0, -40.0),
            _ => (40.0, 0.0),
        };
        assert!((to.x - want.0).abs() < 1e-6 && (to.y - want.1).abs() < 1e-6, "{yaw}: {to:?}");
    }
}

/// A vise holds the part already, or the project has no setup to turn it in: there is
/// no button, and the reason stands there.
#[test]
fn a_turn_that_would_be_refused_is_not_offered() {
    let mut st = job(true, (80.0, 150.0));
    let first = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    let h = dialog(st, "Setup1", "100 mm", 0.0);
    assert!(h.query_by_label("Turn the part 90\u{b0} and place").is_none());
    assert!(h.query_by_label_contains(&format!("would stand in the space of '{first}'")).is_some());

    let mut st = job(false, (80.0, 180.0));
    let own = place(&mut st, &listed("150 mm"), None, VisePlacement::FitStockTurned(90.0));
    let mut h = dialog(st, "", "125 mm", 0.0);
    assert!(h.query_by_label("Turn the part 90\u{b0} and place").is_none());
    assert!(h.query_by_label_contains("names no setup").is_some());
    // The vise of that project goes with its stock all the same.
    let st = h.state_mut();
    st.pending.push_back(CommandKind::SetStockPose { shape: StockShape::Box { dx: 90.0, dy: 180.0, dz: 30.0 }, pos: [0.0; 3], rot: [0.0, 0.0, 0.0, 1.0] });
    st.drain_actions();
    assert!(st.status.contains(&format!("{own} goes with it: jaws 80.000 to 90.000 mm")) && st.status.contains(&format!("moved: {own}")), "{}", *st.status);
}

/// The button of a vise has one name, on the page and in Issues; a block keeps its own.
#[test]
fn the_button_of_a_vise_has_one_name() {
    use crate::egui_app::issues_card::{rows::Fix, seat_rows::label};
    let mut st = job(true, (100.0, 60.0));
    let v = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    let block = camcraft_app::accessory::Accessory::Block { length: 20.0, width: 20.0, height: 20.0 };
    let cmd = camcraft_app::commands::InsertAccessory::new(&st.world, &block, Some("Setup1"), camcraft_app::commands::AccessoryPlacement::At(at(300.0, 0.0, 0.0))).expect("a block");
    let name = cmd.name().to_owned();
    st.history.execute(&st.world, cmd);
    assert_eq!(label(&st, &Fix::SeatFixture(v)), "Put the part in the vise");
    assert_eq!(label(&st, &Fix::SeatFixture(name)), "Seat on the stock");
}

/// A machine whose table has its top at `z`.
fn table_at(st: &State, z: f64) {
    use camcraft_app::machine::{self, AxisLimits, Machine};
    let axis = |n: &str, low: f64| AxisLimits { name: n.into(), travel: Some((low, 1000.0)), ..Default::default() };
    let m = Machine { model: "Bench".into(), axes: vec![axis("X", -1000.0), axis("Y", -1000.0), axis("Z", z)], ..Default::default() };
    machine::set(&st.world, "bench.mch", Some(&m));
}

/// The vise stands on the machine table. A height over the jaws takes it down into the
/// table: the field says so before, the message and the row say so after.
#[test]
fn a_height_that_drives_the_vise_into_the_table_is_said() {
    let raise = |v: &str, above: f64| CommandKind::Holding(HoldingCmd::Raise { setup: Some("Setup1".into()), vise: v.to_owned(), above });
    let (p, hint) = (listed("125 mm"), "the vise ends below the table. Raise the stock first");
    let mut st = job(true, (100.0, 60.0));
    let v = place(&mut st, &p, Some("Setup1"), VisePlacement::FitStock);
    table_at(&st, -p.base_height);
    st.doc_version += 1;
    let mut h = page_of(st, Some("Setup1"));
    assert!(h.query_by_label_contains(hint).is_some(), "before");
    assert!(h.query_by_label_contains("The vise ends below the table by").is_none(), "it stands on it");
    h.state_mut().run(raise(&v, 5.0));
    h.run_steps(4);
    let by = format!("{:.3} mm", p.jaw_height + 5.0 - 30.0);
    assert!(h.state().status.contains(&format!("{v} ends below the table by {by}")), "{}", *h.state().status);
    assert!(h.query_by_label_contains(&format!("The vise ends below the table by {by}")).is_some(), "after");
    // With room under the vise, or with no table, there is nothing to say.
    for z in [Some(-p.base_height - 200.0), None] {
        let mut st = job(true, (100.0, 60.0));
        let v = place(&mut st, &p, Some("Setup1"), VisePlacement::FitStock);
        z.iter().for_each(|z| table_at(&st, *z));
        st.run(raise(&v, 5.0));
        assert!(!st.status.contains("below the table"), "{}", *st.status);
        let h = page_of(st, Some("Setup1"));
        assert!(h.query_by_label_contains("below the table").is_none(), "{z:?}");
    }
}

/// 3 mm between self-centering jaws that close to 3.5 mm is too small, not too wide.
#[test]
fn a_stock_that_is_too_small_turned_is_not_called_too_wide() {
    let h = dialog(job(true, (3.0, 50.0)), "Setup1", "52 mm self-centering", 0.0);
    assert!(h.query_by_label_contains("smaller than the least opening, 3.5 mm").is_some());
    assert!(h.query_by_label_contains("still too wide").is_none());
}

/// The second side: the setup takes the stock over, so the page has no word on the hold.
/// The numbers of the vise stand there, and one line says why there is no more.
#[test]
fn the_second_setup_has_the_numbers_and_says_why_no_more() {
    let mut st = job(true, (100.0, 60.0));
    st.run(CommandKind::AddSetup { carry: false });
    let w = &st.world;
    st.history.execute(w, AlignPartToSetup::turn(w, "Setup2", [180.0, 0.0, 0.0], TurnPivot::PartCentre).expect("turned over"));
    st.doc_version += 1;
    let v = place(&mut st, &listed("125 mm"), Some("Setup2"), VisePlacement::FitStock);
    st.run(CommandKind::Holding(HoldingCmd::Raise { setup: Some("Setup2".into()), vise: v, above: 5.0 }));
    let mut h = page_of(st, Some("Setup2"));
    assert!(good(&h).is_empty(), "{:?}", good(&h));
    let field = |h: &Harness<'_, State>, label: &str| h.query_all_by_role_and_label(egui::accesskit::Role::SpinButton, label).count();
    assert_eq!((field(&h, JAW_OPENING), field(&h, ABOVE)), (1, 1), "{}", *h.state().status);
    let high = listed("125 mm").jaw_height + 5.0 - 30.0;
    assert!(h.query_by_label(PARALLELS).is_some() && h.query_by_label(&format!("{high:.3} mm high")).is_some());
    assert!(h.query_by_label("The hold is not judged: this stock comes from Setup1.").is_some());
    h.run_steps(2);

    // A vise that the user moved, and a stock that is no box, say their own cause.
    let mut st = job(true, (100.0, 60.0));
    let v = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    put(&mut st, &v, at(6.0, 30.0, 0.0));
    assert!(page_of(st, Some("Setup1")).query_by_label("The hold is not judged: you placed this vise, or changed something in it.").is_some());
    let mut st = job(true, (100.0, 60.0));
    let w = &st.world;
    st.history.execute(w, SetStock::new(w, StockShape::Cylinder { diameter: 60.0, height: 30.0 }, Location::default()).expect("a bar"));
    place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    assert!(page_of(st, Some("Setup1")).query_by_label("The hold is not judged: the stock is not a plain box.").is_some());
}

/// "Put the part in the vise" moves the parallels of the user too, as the seat check asks:
/// the message names each fixture, and one undo takes all of it back.
#[test]
fn the_seat_names_the_parallels_of_the_user() {
    use camcraft_app::accessory::Accessory;
    use camcraft_app::commands::{AccessoryPlacement, InsertAccessory};
    let mut st = job(true, (100.0, 60.0));
    let v = place(&mut st, &listed("125 mm").with_opening(60.0), Some("Setup1"), VisePlacement::At(at(0.0, 30.0, -17.0)));
    let bars = Accessory::Parallels { height: 15.0, thickness: 3.0, length: 100.0, spacing: 54.0 };
    let cmd = InsertAccessory::new(&st.world, &bars, Some("Setup1"), AccessoryPlacement::At(at(0.0, 0.0, -17.0))).expect("bars");
    let bars = cmd.name().to_owned();
    st.history.execute(&st.world, cmd);
    st.doc_version += 1;
    let stands = |st: &State| [&v, &bars].map(|n| model::transform_of(&st.world, &model::find_by_name(&st.world, n).expect("there")).expect("placed"));
    let was = stands(&st);
    st.seat_fixture(&v);
    assert!(st.status.contains(&format!("moved: {bars}, {v}")), "{}", *st.status);
    assert!(stands(&st).iter().all(|l| (l.pos.z + 15.0).abs() < 1e-6), "{:?}", stands(&st));
    assert!(st.history.undo(&st.world));
    assert_eq!(stands(&st), was);
}

/// The line of a step says on what the stock lay before only where the seat check has it
/// so: a vise that stands 5 mm under the stock carries nothing.
#[test]
fn the_last_step_names_no_floor_that_carried_nothing() {
    for (low, floor) in [(5.0, false), (0.0, true)] {
        let mut st = job(true, (100.0, 60.0));
        let v = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
        if low > 0.0 {
            put(&mut st, &v, at(0.0, 30.0, -low));
        }
        st.run(CommandKind::Holding(HoldingCmd::Raise { setup: Some("Setup1".into()), vise: v.clone(), above: 5.0 }));
        assert!(st.status.contains("the stock stands 5.000 mm over the jaws"), "{}", *st.status);
        assert_eq!(st.status.contains("the vise floor"), floor, "{low}: {}", *st.status);
        // On what it lies now goes by the same check.
        let now = if floor { "over the jaws, on parallels of 15.000 mm" } else { "over the jaws, with parallels of 15.000 mm in the vise" };
        assert!(st.status.contains(now), "{low}: {}", *st.status);
    }
}

/// A small block that was imported over the vise: the button says why it does not move it,
/// and no line says that the part is held in it, in the status and on the page.
#[test]
fn an_imported_shape_is_not_moved_and_nothing_is_said_of_its_hold() {
    let mut st = job(true, (100.0, 60.0));
    let v = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    put(&mut st, &v, at(0.0, 30.0, -5.0));
    let block = cube(Point3::new(-5.0, -35.0, -60.0), Point3::new(5.0, -25.0, -50.0));
    st.history.execute(&st.world, camcraft_app::commands::UpdateModel::new(&st.world, &v, block).expect("imported"));
    st.doc_version += 1;
    let top = st.history.top_id();
    st.seat_fixture(&v);
    assert!(st.status.contains("has an imported shape") && st.history.top_id() == top, "{}", *st.status);
    assert!(good(&page_of(st, Some("Setup1"))).is_empty());
}

/// "seated" is said where the seat check has the stock in the vise: not of one that stands
/// 5 mm under it.
#[test]
fn seated_is_said_by_the_check() {
    let mut st = job(true, (100.0, 60.0));
    let v = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    assert_eq!(super::seated_words(&st, &v, Some("Setup1")), "seated on the stock");
    put(&mut st, &v, at(0.0, 30.0, -5.0));
    assert_eq!(super::seated_words(&st, &v, Some("Setup1")), "moved to the stock");
    st.seat_fixture(&v);
    assert!(st.status.starts_with(&format!("{v} seated on the stock")), "{}", *st.status);
}

/// An import over a vise and over the pair in it: the page has their place and what the
/// check says, and none of their sizes.
#[test]
fn an_imported_shape_has_its_place_only() {
    let mut st = job(true, (100.0, 60.0));
    let v = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    st.run(CommandKind::Holding(HoldingCmd::Raise { setup: Some("Setup1".into()), vise: v.clone(), above: 5.0 }));
    let block = || cube(Point3::new(-5.0, -5.0, -60.0), Point3::new(5.0, 5.0, -50.0));
    let over = |st: &mut State, n: &str| {
        st.history.execute(&st.world, camcraft_app::commands::UpdateModel::new(&st.world, n, block()).expect("imported"));
        st.doc_version += 1;
    };
    over(&mut st, "Parallels");
    let mut h = page_of(st, Some("Setup1"));
    assert!(good(&h).is_empty() && h.query_by_label("Apply sizes").is_none(), "{:?}", good(&h));
    assert!(h.query_by_label_contains("Built-in parallels").is_none() && h.query_by_label("Imported shape").is_some());
    over(h.state_mut(), &v);
    h.run_steps(3);
    assert!(h.query_by_label_contains("Built-in vise").is_none());
    for row in [JAW_OPENING, ABOVE, PARALLELS] {
        assert!(h.query_by_label(row).is_none(), "{row}");
    }
    assert!(h.query_by_label_contains("Grips").is_none(), "no grip line for a vise that is not built in");
    assert_eq!(h.query_all_by_label("Position").count(), 2, "their places");
}

/// A block 5 mm high that was imported over a pair of 15 mm, between the jaws: the page does
/// not say how high the parallels in the vise are.
#[test]
fn an_imported_pair_in_the_vise_has_no_height() {
    let mut st = job(true, (100.0, 60.0));
    let v = place(&mut st, &listed("125 mm"), Some("Setup1"), VisePlacement::FitStock);
    st.run(CommandKind::Holding(HoldingCmd::Raise { setup: Some("Setup1".into()), vise: v.clone(), above: 5.0 }));
    put(&mut st, "Parallels", at(1.0, 0.0, -15.0));
    let mut h = page_of(st, Some("Setup1"));
    assert!(h.query_by_label("15.000 mm high").is_some(), "the pair of 15 mm, in a vise without a word on its hold");
    let block = cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 5.0));
    let st = h.state_mut();
    st.history.execute(&st.world, camcraft_app::commands::UpdateModel::new(&st.world, "Parallels", block).expect("imported"));
    st.doc_version += 1;
    h.run_steps(3);
    let fact = super::vise_facts::of(h.state(), &v, Some("Setup1")).expect("a vise");
    assert_eq!(fact.steel, ["Parallels"], "the input state");
    assert!(h.query_by_label(PARALLELS).is_none() && h.query_by_label_contains("mm high").is_none());
}

#[path = "vise_card_grips_tests.rs"]
mod grips;
