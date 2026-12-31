//! #7910: a stock that the 125 mm vise holds only turned.

use super::{TurnAdvice, TurnAndPlace, Widths, advice, part_lies, tried};
use crate::commands::{Command, CreateSetup, History, ImportModel, SetStock};
use crate::geometry::{Point3, cube};
use crate::schema::Location;
use crate::stock::StockShape;
use crate::world::new_world;
use crate::{fixture, model, vise};

/// One part `dx` x `dy` x 30 in Setup1, its stock the same box.
fn job(dx: f64, dy: f64) -> (flecs_ecs::prelude::World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(dx, dy, 30.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz: 30.0 }, Location::default()).expect("stock"));
    (world, h)
}

fn one_twenty_five() -> vise::ViseParams {
    vise::size("125 mm").expect("125 mm").half_open()
}

fn stock_sides(world: &flecs_ecs::prelude::World) -> (f64, f64) {
    let b = model::stock_world_aabb_for(world, Some("Setup1")).expect("stock");
    (b.max.x - b.min.x, b.max.y - b.min.y)
}

#[test]
fn a_stock_that_fits_only_turned_is_offered_the_turn_and_placed_in_one_step() {
    let (world, mut h) = job(100.0, 180.0);
    assert_eq!(part_lies(&world, "Setup1"), Some((false, 0)), "not turned yet");
    let vise = one_twenty_five();
    let got = advice(&world, &vise, Some("Setup1"), 0.0);
    // The part turns about its middle X 50, Y 90: the fixed jaw at the back, at Y 140.
    let Some(TurnAdvice::FitsTurned { widths, at, moved, holds }) = got else { panic!("{got:?}") };
    assert_eq!((widths, moved, holds), (Widths { across: 180.0, opens: 160.0, turned: 100.0 }, vec![], true));
    let batch = TurnAndPlace::new(&world, "Setup1", &vise, 0.0).expect("turn and place");
    assert_eq!(batch.at, at);
    h.execute(&world, batch);
    let (sx, sy) = stock_sides(&world);
    assert!((sx - 180.0).abs() < 1e-6 && (sy - 100.0).abs() < 1e-6, "the stock turned with the part: {sx} x {sy}");
    let vises = fixture::tagged(&world, Some("Setup1"));
    let (_, e) = vises.first().expect("the vise is placed");
    let placed = fixture::def_of(&world, e).and_then(|d| d.vise).expect("a built-in vise");
    assert!((placed.opening - 100.0).abs() < 1e-6, "the jaws close on the turned stock: {}", placed.opening);
    assert!(advice(&world, &vise, Some("Setup1"), 0.0).is_none(), "it fits now");
    assert_eq!(part_lies(&world, "Setup1"), Some((false, 90)), "the Stock group reads the turn");
    assert!(h.undo(&world), "one undo step");
    assert!(fixture::tagged(&world, Some("Setup1")).is_empty(), "undo takes the vise away");
    let (sx, sy) = stock_sides(&world);
    assert!((sx - 100.0).abs() < 1e-6 && (sy - 180.0).abs() < 1e-6, "and turns the stock back: {sx} x {sy}");
}

#[test]
fn a_stock_too_wide_both_ways_names_the_smallest_vise_that_holds_it() {
    let (world, _h) = job(240.0, 250.0);
    let Some(TurnAdvice::FitsNeither { widths, other }) = advice(&world, &one_twenty_five(), Some("Setup1"), 0.0) else {
        panic!("too wide both ways");
    };
    assert_eq!(widths, Widths { across: 250.0, opens: 160.0, turned: 240.0 });
    let name = other.and_then(|o| vise::preset(o.size)).map(|s| s.label);
    assert_eq!(name, Some("200 mm"), "the 200 mm vise opens 260");
    assert!(other.is_some_and(|o| o.holds) && matches!(tried(&world, &vise::size("200 mm").expect("200 mm").half_open(), Some("Setup1"), 0.0), Ok(Some(_))));
    assert!(TurnAndPlace::new(&world, "Setup1", &one_twenty_five(), 0.0).is_err(), "turning does not help: refused by name");
}

/// The user picked a self-centering vise, and 140 x 150 is too wide for it both ways. The
/// 4 in vise with a fixed jaw opens 152.4 and is the smallest one: the self-centering one
/// that opens 208 is named, as the user wants that kind.
#[test]
fn the_vise_that_is_named_is_of_the_kind_that_the_user_picked() {
    let (world, _h) = job(140.0, 150.0);
    for (picked, named) in [("80 mm self-centering", "125 mm self-centering"), ("100 mm", "4 in")] {
        let got = advice(&world, &vise::size(picked).expect("listed").half_open(), Some("Setup1"), 0.0);
        let Some(TurnAdvice::FitsNeither { other: Some(o), .. }) = got else { panic!("{picked}: {got:?}") };
        assert_eq!(vise::preset(o.size).map(|s| s.label), Some(named), "{picked}");
    }
}

#[test]
fn a_stock_that_fits_gets_no_advice() {
    let (world, _h) = job(180.0, 100.0);
    assert_eq!(advice(&world, &one_twenty_five(), Some("Setup1"), 0.0), None);
}

/// The plan leaves the world as it found it until it is executed.
#[test]
fn planning_writes_nothing() {
    let (world, _h) = job(100.0, 180.0);
    let batch = TurnAndPlace::new(&world, "Setup1", &one_twenty_five(), 0.0).expect("plan");
    let (sx, sy) = stock_sides(&world);
    assert!((sx - 100.0).abs() < 1e-6 && (sy - 180.0).abs() < 1e-6, "{sx} x {sy}");
    assert!(fixture::tagged(&world, Some("Setup1")).is_empty());
    batch.apply(&world);
    assert!(!fixture::tagged(&world, Some("Setup1")).is_empty());
}
