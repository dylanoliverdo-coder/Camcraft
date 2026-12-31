//! What the post says of the workholding stands on the page, and its buttons answer
//! it. The stock is 100 x 60 x 30 on Z 0, in a 125 mm vise, worked out by hand.
//! Provenance: our own tests.

use egui_kittest::kittest::Queryable;

use camcraft_app::commands::{ActivateSetup, CreateSetup, InsertVise, SetStock, VisePlacement};
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::vise::{self, ViseParams, ViseStyle};
use camcraft_app::{fixture, model};

use super::PUT_IN_VISE;
use crate::egui_app::suites::fixture_vise_tests::page_of;
use crate::state::{CommandKind, State};

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), ..Location::default() }
}

/// `setups` setups, each with its own stock, and the first one active.
fn job(setups: usize) -> State {
    let mut st = State::new();
    for i in 1..=setups {
        let name = format!("Setup{i}");
        st.history.execute(&st.world, CreateSetup::new(&st.world, Some(&name), None).expect("a setup"));
        st.history.execute(&st.world, ActivateSetup::new(&st.world, Some(&name)).expect("active"));
        st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, Location::default()).expect("stock"));
    }
    st.history.execute(&st.world, ActivateSetup::new(&st.world, Some("Setup1")).expect("active"));
    st.doc_version += 1;
    st
}

fn place(st: &mut State, setup: &str, p: &ViseParams, to: VisePlacement) -> String {
    let cmd = InsertVise::new(&st.world, p, Some(setup), to).expect("a vise");
    let name = cmd.name().to_owned();
    st.history.execute(&st.world, cmd);
    st.doc_version += 1;
    name
}

fn vise_60() -> ViseParams {
    vise::size("125 mm").expect("125 mm").half_open().with_opening(60.0)
}

/// The place across the jaws, the height and the opening.
fn stands(st: &State, name: &str) -> (f64, f64, f64) {
    let e = model::find_by_name(&st.world, name).expect("there");
    let p = model::transform_of(&st.world, &e).expect("placed").pos;
    (p.y, p.z, fixture::def_of(&st.world, &e).and_then(|d| d.vise).expect("a vise").opening)
}

fn is(st: &State, name: &str, want: (f64, f64, f64)) {
    let now = stands(st, name);
    assert!((now.0 - want.0).abs() + (now.1 - want.1).abs() + (now.2 - want.2).abs() < 1e-6, "{now:?}, not {want:?}");
}

/// The stock as the Stock group sets it.
fn restock(st: &mut State, dy: f64, z: f64) {
    st.pending.push_back(CommandKind::SetStockPose { shape: StockShape::Box { dx: 100.0, dy, dz: 30.0 }, pos: [0.0, 0.0, z], rot: [0.0, 0.0, 0.0, 1.0] });
    st.drain_actions();
}

#[test]
fn a_vise_by_position_is_held_on_the_page_and_put_right_there() {
    let mut st = job(1);
    let name = place(&mut st, "Setup1", &vise_60(), VisePlacement::At(at(0.0, 30.0, 0.0)));
    assert!(super::lines(&st, Some("Setup1")).is_empty(), "it stands right: {:?}", super::lines(&st, Some("Setup1")));
    restock(&mut st, 64.0, 2.0);
    is(&st, &name, (30.0, 0.0, 60.0));
    let mut h = page_of(st, Some("Setup1"));
    assert!(h.query_by_label_contains("starts 2.000 mm over its floor").is_some(), "the cause of the hold is on the page");
    assert!(h.query_by_label("Open to stock").is_none(), "one way out at a time");
    let top = h.state().history.top_id();
    h.get_by_label(PUT_IN_VISE).click();
    h.run_steps(4);
    is(h.state(), &name, (32.0, 2.0, 64.0));
    assert!(h.query_by_label(PUT_IN_VISE).is_none() && h.query_by_label_contains("over its floor").is_none(), "answered");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world) && st.history.top_id() == top, "one undo step");
    is(st, &name, (30.0, 0.0, 60.0));
}

#[test]
fn the_stock_of_the_page_takes_a_fitted_vise_along() {
    let mut st = job(1);
    let name = place(&mut st, "Setup1", &vise_60(), VisePlacement::FitStock);
    let top = st.history.top_id();
    restock(&mut st, 70.0, 3.0);
    is(&st, &name, (35.0, 3.0, 70.0));
    let said = st.status.to_string();
    assert!(said.contains(&format!("{name} goes with it: jaws 60.000 to 70.000 mm")), "{said}");
    assert!(st.holding_said(&name).is_some(), "and on its row");
    assert!(st.history.undo(&st.world) && st.history.top_id() == top, "one undo step");
    is(&st, &name, (30.0, 0.0, 60.0));
    st.doc_version += 1;
    // The same stock again moves nothing and names no vise.
    restock(&mut st, 60.0, 0.0);
    assert_eq!(st.status.as_str(), "stock set");
    // One that it cannot hold: the stock is set, the vise stays, and both are said.
    restock(&mut st, 900.0, 0.0);
    is(&st, &name, (30.0, 0.0, 60.0));
    assert!(st.status.contains(&format!("the vise stays: '{name}' cannot hold the new stock")), "{}", *st.status);
    assert_eq!(super::lines(&st, Some("Setup1")).len(), 1, "and the post is held");
}

/// The line of one setup is not on the page of another one.
#[test]
fn the_page_of_a_setup_has_the_lines_of_its_own_fixtures() {
    let mut st = job(2);
    let one = place(&mut st, "Setup1", &vise_60(), VisePlacement::FitStock);
    let two = place(&mut st, "Setup2", &vise_60(), VisePlacement::At(at(0.0, 32.0, 0.0)));
    assert!(super::lines(&st, Some("Setup1")).is_empty());
    assert!(super::lines(&st, Some("Setup2"))[0].contains(&two));
    assert!(super::held(&st, &two) && !super::held(&st, &one));
    // The stock of the first setup leaves the vise of the second one.
    let was = stands(&st, &two);
    restock(&mut st, 70.0, 0.0);
    is(&st, &one, (35.0, 0.0, 70.0));
    is(&st, &two, was);
}

/// Jaws with a step of 3 mm: the page says 3 mm and asks nothing.
#[test]
fn a_small_grip_is_shown_and_asks_nothing() {
    let mut p = vise::presets().map(|s| s.half_open()).find(|p| matches!(p.style, ViseStyle::SelfCentering(_)) && p.max_opening >= 100.0).expect("a self-centering vise");
    if let ViseStyle::SelfCentering(sc) = &mut p.style {
        (sc.lip_height, sc.lip_depth, sc.grip_depth, sc.grip_width) = (0.0, 0.0, 3.0, 1.5);
    }
    let mut st = job(1);
    place(&mut st, "Setup1", &p, VisePlacement::FitStock);
    assert!(super::lines(&st, Some("Setup1")).is_empty(), "{:?}", super::lines(&st, Some("Setup1")));
    let h = page_of(st, Some("Setup1"));
    assert!(h.query_by_label_contains("Grips 3.000 mm of stock").is_some() && h.query_by_label("27.000 mm").is_some(), "grip, and the stock over the jaws");
    assert!(h.query_by_label(PUT_IN_VISE).is_none());
}

/// The vise stands over the parallels in it, by the names' order or not.
#[test]
fn what_holds_the_part_stands_first() {
    let mut st = job(1);
    let name = place(&mut st, "Setup1", &vise_60(), VisePlacement::FitStock);
    st.pending.push_back(CommandKind::Holding(crate::state::HoldingCmd::Raise { setup: Some("Setup1".into()), vise: name.clone(), above: 20.0 }));
    st.drain_actions();
    let h = page_of(st, Some("Setup1"));
    assert!(name.as_str() > "Parallels");
    assert!(h.get_by_label(&name).rect().top() < h.get_by_label("Parallels").rect().top());
}

/// The place form is open while the vise is put right: its numbers are read again, so
/// Apply does not move the vise back.
#[test]
fn an_open_place_form_follows_the_vise() {
    let mut st = job(1);
    let name = place(&mut st, "Setup1", &vise_60(), VisePlacement::At(at(0.0, 30.0, -4.0)));
    let mut h = page_of(st, Some("Setup1"));
    crate::egui_app::fixture_menu_util::item_menu(&mut h, &name, "Place…");
    assert!((h.state().fixture_ui.z + 4.0).abs() < 1e-9);
    h.get_by_label(PUT_IN_VISE).click();
    h.run_steps(4);
    is(h.state(), &name, (30.0, 0.0, 60.0));
    assert!(h.state().fixture_ui.z.abs() < 1e-9, "{}", h.state().fixture_ui.z);
    h.get_by_label("Apply").click();
    h.run_steps(4);
    is(h.state(), &name, (30.0, 0.0, 60.0));
    // A number that is typed and not applied is not read over by a still page.
    crate::egui_app::suites::fixture_vise_tests::type_in(&mut h, "Place Z", 0, "-9");
    h.run_steps(4);
    assert!((h.state().fixture_ui.z + 9.0).abs() < 1e-9);
}
