//! #8281, the review of `a5ca811feb` (done means 4): the page shows a cell
//! as selected only while the origin is on it in the box that the page
//! measures now. A setup that takes a carried stock is measured on the
//! material, whatever its own unread block does.
//! Provenance: our own tests over our own page logic; no vendor material.

use camcraft_app::commands::{ActivateSetup, CreateSetup, ImportModel, MoveModel, SetSetupStockSource, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::{model, setup, wcs_stock_anchor};

use crate::interact;
use crate::state::State;
use crate::wcs_anchor_z::{bracket_cell, place_cell};

const SW: usize = 6;

fn settle(st: &mut State) {
    st.drain_actions();
    st.sync_setup_ui();
}

/// The active setup's block: 40 x 30 at the origin, `dz` high.
fn block(st: &mut State, dz: f64) {
    let cmd = SetStock::new(&st.world, StockShape::Box { dx: 40.0, dy: 30.0, dz }, Location::default()).expect("stock");
    st.history.execute(&st.world, cmd);
    settle(st);
}

fn activate(st: &mut State, name: &str) {
    st.history.execute(&st.world, ActivateSetup::new(&st.world, Some(name)).expect("activate"));
    settle(st);
}

fn click_sw_top(st: &mut State) {
    st.wcs_ui.anchor_z = 2;
    let (at, _) = interact::anchor_points(st)[SW];
    place_cell(st, SW, at);
    settle(st);
}

/// S1 and its copy S2 on a 20 mm block, S2 active.
fn two_setups() -> State {
    let mut st = State::new();
    block(&mut st, 20.0);
    st.history.execute(&st.world, CreateSetup::new(&st.world, Some("S1"), None).expect("S1"));
    st.history.execute(&st.world, CreateSetup::new(&st.world, Some("S2"), Some("S1")).expect("S2"));
    settle(&mut st);
    st
}

fn carry(st: &mut State) {
    st.history.execute(&st.world, SetSetupStockSource::new(&st.world, "S2", StockSource::FromPrevious).expect("carry"));
    settle(st);
}

fn z_of_s2(st: &State) -> f64 {
    model::transform_of(&st.world, &setup::wcs_entity(&st.world, Some("S2")).expect("WCS")).expect("placed").pos.z
}

/// The should-fix: S2 anchored on its own block, then on the carried
/// stock. S1's block goes to 18 mm and takes S2's origin along, so the cell
/// stays selected. An origin 2 mm over the material, still on the unread
/// `S2/Stock`, is on no cell.
#[test]
fn a_cell_of_an_unread_block_is_not_shown_as_selected() {
    let mut st = two_setups();
    click_sw_top(&mut st);
    assert!(wcs_stock_anchor::of_setup(&st.world, Some("S2")).is_some(), "anchored on its own block");
    assert_eq!(bracket_cell(&st), Some(SW));
    carry(&mut st);
    assert_eq!(bracket_cell(&st), Some(SW), "the origin is on the material's corner too");
    activate(&mut st, "S1");
    block(&mut st, 18.0);
    activate(&mut st, "S2");
    assert_eq!(z_of_s2(&st), 18.0, "S2's origin goes with the stock S2 takes");
    assert_eq!(bracket_cell(&st), Some(SW), "on the material's corner");
    let wcs = setup::wcs_entity(&st.world, Some("S2")).expect("WCS");
    let mut at = model::transform_of(&st.world, &wcs).expect("placed");
    at.pos.z = 20.0;
    model::set_transform(&st.world, &wcs, at);
    assert!(interact::anchor_points(&st)[SW].0[2] < 19.0, "the page measures the material");
    assert_eq!(bracket_cell(&st), None, "the origin is not on the material");
}

/// The unread block changes: the origin stays on the material's corner, so
/// the cell stays selected.
#[test]
fn a_change_of_the_unread_block_leaves_the_cell_selected() {
    let mut st = two_setups();
    click_sw_top(&mut st);
    carry(&mut st);
    block(&mut st, 30.0);
    assert_eq!(z_of_s2(&st), 20.0, "S2's origin stays");
    assert_eq!(bracket_cell(&st), Some(SW));
}

/// The same law for a fixed cell on the carried material and for one on the
/// model bounds: the box went away under the origin.
#[test]
fn a_fixed_cell_is_not_shown_once_its_box_moved() {
    let mut st = two_setups();
    carry(&mut st);
    click_sw_top(&mut st);
    assert_eq!(wcs_stock_anchor::of_setup(&st.world, Some("S2")), None, "fixed");
    assert_eq!(bracket_cell(&st), Some(SW));
    activate(&mut st, "S1");
    block(&mut st, 18.0);
    activate(&mut st, "S2");
    assert_eq!(bracket_cell(&st), None, "the material's top is 2 mm lower");

    let mut st = State::new();
    st.history.execute(&st.world, ImportModel::from_mesh("Part", cube(Point3::ZERO, Point3::new(20.0, 20.0, 8.0))));
    st.wcs_ui.anchor_source = 1;
    settle(&mut st);
    click_sw_top(&mut st);
    assert_eq!(bracket_cell(&st), Some(SW));
    let away = Location { pos: Point3::new(5.0, 0.0, 0.0), ..Location::default() };
    st.history.execute(&st.world, MoveModel::new(&st.world, "Part", away).expect("move"));
    settle(&mut st);
    assert_eq!(bracket_cell(&st), None, "the part's corner moved away");
}
