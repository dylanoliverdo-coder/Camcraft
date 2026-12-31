//! The stock raised in the vise, with numbers worked out by hand.

use super::RaiseInVise;
use crate::commands::{History, InsertVise, SetStock, VisePlacement};
use crate::geometry::Point3;
use crate::schema::Location;
use crate::stock::StockShape;
use crate::vise;
use crate::world::new_world;
use crate::seat_check::facts::{On, vise_facts};
use crate::{fixture, model};

type World = flecs_ecs::prelude::World;

/// A stock 100 x 60 x 30 on Z 0 in a vise on its floor, and the vise.
fn job() -> (World, History, String) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, crate::commands::CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, Location::default()).expect("stock"));
    let name = place(&world, &mut h, VisePlacement::FitStock);
    (world, h, name)
}

fn place(world: &World, h: &mut History, to: VisePlacement) -> String {
    let p = vise::size("125 mm").expect("125 mm").half_open();
    let cmd = InsertVise::new(world, &p, Some("Setup1"), to).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

fn z(world: &World, name: &str) -> f64 {
    model::transform_of(world, &model::find_by_name(world, name).expect("there")).expect("placed").pos.z
}

fn above(world: &World, name: &str) -> f64 {
    vise_facts(world, Some("Setup1")).into_iter().find(|f| f.vise == name).and_then(|f| f.above).expect("over the jaws")
}

/// The height of what carries the stock in `vise`; `None` on its floor.
fn pair_in(world: &World, vise: &str) -> Option<f64> {
    let f = vise_facts(world, Some("Setup1")).into_iter().find(|f| f.vise == vise).expect("a vise");
    match f.sound().map(|s| s.on.clone()) {
        Some(On::Steel { height, .. }) => Some(height),
        _ => None,
    }
}

fn names(world: &World) -> Vec<String> {
    fixture::tagged(world, Some("Setup1")).into_iter().map(|(n, _)| n).collect()
}

#[test]
fn a_typed_height_puts_a_pair_under_the_stock_and_a_new_one_changes_that_pair() {
    let (world, mut h, vise) = job();
    let jaw = vise::size("125 mm").expect("125 mm").half_open().jaw_height;
    assert!((above(&world, &vise) - (30.0 - jaw)).abs() < 1e-9, "on the floor");
    assert_eq!(pair_in(&world, &vise), None);
    // 5 mm, then a quarter inch: the pair is as high as the jaws and that, less 30.
    let mut first = Vec::new();
    for over in [5.0, 6.35] {
        let cmd = RaiseInVise::new(&world, Some("Setup1"), &vise, over).expect("raises");
        let high = jaw + over - 30.0;
        assert!((cmd.height().expect("a pair") - high).abs() < 1e-9);
        h.execute(&world, cmd);
        assert!((above(&world, &vise) - over).abs() < 1e-9 && (z(&world, &vise) + high).abs() < 1e-9, "{over}");
        assert!((pair_in(&world, &vise).expect("a pair") - high).abs() < 1e-9);
        assert_eq!(names(&world).len(), 2, "one pair: {:?}", names(&world));
        assert!(crate::seat_check::findings(&world).is_empty(), "{:?}", crate::seat_check::findings(&world));
        if first.is_empty() { first = names(&world) } else { assert_eq!(names(&world), first, "the same pair") }
    }
    assert!(h.undo(&world));
    assert!((above(&world, &vise) - 5.0).abs() < 1e-9, "one undo step");
    // The height of the floor takes the pair out.
    let floor = RaiseInVise::new(&world, Some("Setup1"), &vise, 30.0 - jaw).expect("down");
    assert_eq!(floor.height(), None);
    h.execute(&world, floor);
    assert_eq!((names(&world), z(&world, &vise)), (vec![vise.clone()], 0.0));
    assert!(h.undo(&world));
    assert_eq!(names(&world), first);
}

#[test]
fn another_vise_keeps_its_own_pair() {
    let (world, mut h, one) = job();
    h.execute(&world, RaiseInVise::new(&world, Some("Setup1"), &one, 5.0).expect("raises"));
    // The second one stands beside the first, round nothing.
    let two = place(&world, &mut h, VisePlacement::At(Location { pos: Point3::new(500.0, 30.0, 0.0), ..Location::default() }));
    assert_eq!(pair_in(&world, &two), None);
    assert!(pair_in(&world, &one).is_some());
    // Steel in the other vise is no steel in this one.
    let block = crate::accessory::Accessory::Block { length: 20.0, width: 20.0, height: 5.0 };
    let at = Location { pos: Point3::new(500.0, 0.0, 0.0), ..Location::default() };
    h.execute(&world, crate::commands::InsertAccessory::new(&world, &block, Some("Setup1"), crate::commands::AccessoryPlacement::At(at)).expect("block"));
    h.execute(&world, RaiseInVise::new(&world, Some("Setup1"), &one, 7.0).expect("raises"));
    assert!((above(&world, &one) - 7.0).abs() < 1e-9);
}

#[test]
fn a_height_under_the_floor_and_steel_in_the_vise_are_refused() {
    let (world, mut h, vise) = job();
    let why = |world: &World, over| RaiseInVise::new(world, Some("Setup1"), &vise, over).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why(&world, -5.0).contains("must be zero or more"), "{}", why(&world, -5.0));
    let block = crate::accessory::Accessory::Block { length: 20.0, width: 20.0, height: 5.0 };
    let cmd = crate::commands::InsertAccessory::new(&world, &block, Some("Setup1"), crate::commands::AccessoryPlacement::At(Location::default())).expect("block");
    h.execute(&world, cmd);
    assert!(why(&world, 5.0).contains("take it out first"), "{}", why(&world, 5.0));
}

/// Jaws with a grip step hold 3 mm of the stock: 27 mm stand over them, and no
/// pair goes under the stock.
#[test]
fn a_vise_with_a_grip_step_tells_its_height_and_takes_no_parallels() {
    let (world, mut h, vise) = job();
    h.execute(&world, crate::commands::DeleteFixture::new(&world, &vise).expect("gone"));
    let cmd = InsertVise::new(&world, &super::super::vise_refit::grip_step(3.0), Some("Setup1"), VisePlacement::FitStock).expect("fits");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert!((above(&world, &name) - 27.0).abs() < 1e-9, "{}", above(&world, &name));
    let why = RaiseInVise::new(&world, Some("Setup1"), &name, 28.0).err().expect("refused").to_string();
    assert!(why.contains("grip-jaw vise"), "{why}");
}
