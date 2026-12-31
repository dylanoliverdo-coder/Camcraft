//! #8281, the review of `a5ca811feb`: a setup that took what an earlier
//! setup leaves goes back to its own stock. The origin goes onto the same point
//! of that block, as it is then, in the hold of the setup before it and in
//! another hold (#320).
//! Provenance: our own fixtures over our own WCS, setup and stock commands.
//!
//! Gate map (#8281): covers app::commands::wcs_follow_stock (goes_to),
//! app::setup_rehold (own_block, standing_block).
//! Lane shape (M4.4): all tests here run in seconds.

use camcraft_app::commands::{
    ActivateSetup, AlignPartToSetup, CreateSetup, DeleteSetup, History, ImportModel, MoveModel, SetSetupRelative, SetSetupStockSource, SetStock,
    SetWcsOrigin,
};
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use camcraft_app::{model, setup, wcs_stock_anchor};
use flecs_ecs::prelude::World;

/// A 100 x 60 x 20 part in a block of its size; A and its copy B, both
/// anchored on min/min/max of their own block.
fn world() -> (World, History) {
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(100.0, 60.0, 20.0))));
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 20.0 }, at).expect("stock"));
    h.execute(&w, CreateSetup::new(&w, Some("A"), None).expect("A"));
    h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("A"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    h.execute(&w, CreateSetup::new(&w, Some("B"), Some("A")).expect("B"));
    (w, h)
}

fn origin(w: &World, name: &str) -> [f64; 3] {
    let p = model::transform_of(w, &setup::wcs_entity(w, Some(name)).expect("WCS")).expect("placed").pos;
    [p.x, p.y, p.z]
}

fn corner(w: &World, name: &str) -> [f64; 3] {
    wcs_stock_anchor::point(&model::stock_world_aabb_for(w, Some(name)).expect("a box"), [0, 0, 2])
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
}

fn turn(w: &World, h: &mut History, name: &str, deg: [f64; 3]) {
    h.execute(w, AlignPartToSetup::angles(w, name, deg).expect("a turn"));
}

/// The top corner of the block that B's carried stock is cut from.
fn carried(w: &World) -> [f64; 3] {
    let (_, block, _) = setup_stock::carried_origin_stock(w, Some("B")).expect("A's block as B holds it");
    wcs_stock_anchor::point(&block, [0, 0, 2])
}

/// B's own block grown to 30 mm: its origin goes to that corner.
fn grown() -> (World, History) {
    let (w, mut h) = world();
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, at).expect("grow B"));
    assert!(near(origin(&w, "B"), [0.0, 0.0, 30.0]), "{:?}", origin(&w, "B"));
    (w, h)
}

/// B stands turned on another block of its own, its origin on that block.
/// The carried stock takes the origin onto A's block and its own stock, a
/// new block in that hold (#320), brings it onto that block as it is then.
/// An origin that is not on the carried block stays.
#[test]
fn a_new_block_of_its_own_takes_the_origin_from_the_carried_block() {
    for moved_off in [false, true] {
        let (w, mut h) = world();
        turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
        h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
        let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 120.0, dy: 40.0, dz: 90.0 }, at).expect("another block"));
        h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("B"), [0, 0, 2], IDENTITY_Q).expect("corner"));
        let own = origin(&w, "B");
        h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::FromPrevious).expect("carried"));
        assert!(near(origin(&w, "B"), carried(&w)), "{:?} {:?}", origin(&w, "B"), carried(&w));
        let off = [3.0, 4.0, 5.0];
        if moved_off {
            let e = setup::wcs_entity(&w, Some("B")).expect("WCS");
            model::set_transform(&w, &e, Location { pos: Point3::new(3.0, 4.0, 5.0), ..Location::default() });
        }
        let shape = StockShape::Box { dx: 110.0, dy: 44.0, dz: 96.0 };
        h.execute(&w, SetStock::new(&w, shape, at).expect("changed while it is not read"));
        assert!(!near(corner(&w, "B"), own));
        let before = origin(&w, "B");
        h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own again"));
        assert!(near(origin(&w, "B"), if moved_off { off } else { corner(&w, "B") }), "{moved_off}: {:?}", origin(&w, "B"));
        assert!(h.undo(&w) && near(origin(&w, "B"), before), "undo");
    }
}

/// The turn back into A's hold gives B its own block again: an origin that
/// stands on that block, not on the carried one, goes with it in that turn.
#[test]
fn a_turn_back_onto_the_own_stock_carries_the_origin() {
    let (w, mut h) = world();
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    assert_eq!(setup_stock::effective(&w, "B"), Some(StockSource::FromPrevious));
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 120.0, dy: 40.0, dz: 90.0 }, at).expect("another block"));
    let e = setup::wcs_entity(&w, Some("B")).expect("WCS");
    let [x, y, z] = corner(&w, "B");
    assert!(!near([x, y, z], carried(&w)), "not on the carried block");
    model::set_transform(&w, &e, Location { pos: Point3::new(x, y, z), ..Location::default() });
    turn(&w, &mut h, "B", [0.0; 3]);
    assert_eq!(setup_stock::effective(&w, "B"), Some(StockSource::Own));
    assert!(near(origin(&w, "B"), corner(&w, "B")) && !near(corner(&w, "B"), [x, y, z]), "{:?} {:?}", origin(&w, "B"), corner(&w, "B"));
}

/// Back on its own stock in A's hold, the origin is where it stood before it
/// went with the carried stock, as B's block did not change: also over a turn there and back,
/// and in a saved and reopened file.
#[test]
fn its_own_stock_in_the_same_hold_puts_the_origin_back_where_it_stood() {
    for (dx, dz, via) in [(140.0, 20.0, "link"), (100.0, 18.0, "link"), (100.0, 30.0, "link"), (100.0, 18.0, "turn"), (100.0, 18.0, "file")] {
        let (mut w, mut h) = world();
        h.execute(&w, ActivateSetup::new(&w, Some("A")).expect("A"));
        let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx, dy: 60.0, dz }, at).expect("A's block"));
        if via == "turn" {
            turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
            turn(&w, &mut h, "B", [180.0, 0.0, 0.0]);
        } else {
            h.execute(&w, SetSetupRelative::link(&w, "B", "A", [0.0; 3]).expect("link"));
        }
        assert!(near(origin(&w, "B"), carried(&w)), "{dx} {dz} {via}: carried: {:?}", origin(&w, "B"));
        if via == "file" {
            let dir = tempfile::tempdir().expect("a folder");
            let path = dir.path().join("left.camcraft");
            camcraft_app::project::save(&w, &path).expect("save");
            w = new_world();
            camcraft_app::project::load(&w, &path).expect("load");
            h = History::default();
        }
        match via {
            "turn" => turn(&w, &mut h, "B", [0.0; 3]),
            _ => h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own")),
        }
        assert!(near(origin(&w, "B"), [0.0, 0.0, 20.0]), "{dx} {dz} {via}: {:?}", origin(&w, "B"));
    }
}

/// The two blocks are alike when B takes the carried stock, so nothing moves
/// then. A's block grows and takes the origin along; back on its own stock
/// the origin is where it stood.
#[test]
fn a_move_with_the_carried_stock_ends_on_the_own_block() {
    let (w, mut h) = world();
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::FromPrevious).expect("carried"));
    h.execute(&w, ActivateSetup::new(&w, Some("A")).expect("A"));
    for dz in [30.0, 40.0] {
        let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 60.0, dz }, at).expect("grow A"));
        assert!(near(origin(&w, "B"), [0.0, 0.0, dz]), "{:?}", origin(&w, "B"));
    }
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
    assert!(near(origin(&w, "B"), [0.0, 0.0, 20.0]), "{:?}", origin(&w, "B"));
}

/// With A deleted B is the first setup: it starts from its own block.
#[test]
fn a_deleted_first_setup_puts_the_origin_on_the_own_block() {
    let (w, mut h) = grown();
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::FromPrevious).expect("carried"));
    assert!(near(origin(&w, "B"), [0.0, 0.0, 20.0]), "{:?}", origin(&w, "B"));
    h.execute(&w, DeleteSetup::new(&w, "A").expect("delete A"));
    assert!(near(origin(&w, "B"), corner(&w, "B")) && near(corner(&w, "B"), [0.0, 0.0, 30.0]), "{:?}", origin(&w, "B"));
}

/// The part under B's own block moves alone while B reads A's: the origin
/// stays on A's block, and the return finds B's block where it is then.
#[test]
fn an_own_block_that_moves_alone_gets_the_origin_at_the_return() {
    let (w, mut h) = world();
    h.execute(&w, ImportModel::from_mesh("two", cube(Point3::ZERO, Point3::new(100.0, 60.0, 20.0))));
    h.execute(&w, SetStock::new(&w, StockShape::FromModel { source: "two".into() }, Location::default()).expect("from the part"));
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::FromPrevious).expect("carried"));
    h.execute(&w, MoveModel::new(&w, "two", Location { pos: Point3::new(0.0, 0.0, -5.0), ..Location::default() }).expect("move"));
    assert!(near(origin(&w, "B"), [0.0, 0.0, 20.0]), "{:?}", origin(&w, "B"));
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
    assert!(near(origin(&w, "B"), [0.0, 0.0, 15.0]) && near(corner(&w, "B"), [0.0, 0.0, 15.0]), "{:?}", origin(&w, "B"));
}

/// The turn that brings B back into A's hold ends on B's block too.
#[test]
fn a_turn_there_and_back_ends_on_the_own_block() {
    let (w, mut h) = world();
    h.execute(&w, ActivateSetup::new(&w, Some("A")).expect("A"));
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, at).expect("grow A"));
    turn(&w, &mut h, "B", [0.0, 0.0, 90.0]);
    assert!(near(origin(&w, "B"), carried(&w)) && !near(corner(&w, "B"), [0.0, 0.0, 20.0]), "{:?}", origin(&w, "B"));
    turn(&w, &mut h, "B", [0.0; 3]);
    assert!(near(origin(&w, "B"), [0.0, 0.0, 20.0]) && near(corner(&w, "B"), [0.0, 0.0, 20.0]), "{:?}", origin(&w, "B"));
}

/// B's block, 100 x 60 x `dz`, stated while B is active.
fn state(w: &World, h: &mut History, dz: f64) {
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(w, SetStock::new(w, StockShape::Box { dx: 100.0, dy: 60.0, dz }, at).expect("a block"));
}

/// The user states another own block while B does not read it: the point the
/// origin left is on no block any more. The origin goes onto that point of the
/// stated block, as it does when B reads it: not to the Z30 it followed to (18
/// mm over the new block), and not to where the part took it.
#[test]
fn another_own_block_takes_the_origin_onto_its_corner() {
    for via in ["followed", "file", "copy", "part move", "turn"] {
        let (mut w, mut h) = if ["part move", "turn"].contains(&via) { world() } else { grown() };
        let mut name = "B";
        if via == "file" {
            let dir = tempfile::tempdir().expect("a folder");
            let path = dir.path().join("placed.camcraft");
            camcraft_app::project::save(&w, &path).expect("save");
            w = new_world();
            camcraft_app::project::load(&w, &path).expect("load");
            h = History::default();
        }
        if via == "copy" {
            h.execute(&w, CreateSetup::new(&w, Some("C"), Some("B")).expect("C"));
            name = "C";
        }
        if via == "turn" {
            turn(&w, &mut h, name, [90.0, 0.0, 0.0]);
        } else {
            h.execute(&w, SetSetupStockSource::new(&w, name, StockSource::FromPrevious).expect("carried"));
        }
        if via == "part move" {
            h.execute(&w, MoveModel::new(&w, "part", Location { pos: Point3::new(7.0, 3.0, 2.0), ..Location::default() }).expect("move"));
        }
        assert_eq!(setup::active(&w).as_deref(), Some(name), "{via}");
        state(&w, &mut h, 12.0);
        if via == "turn" {
            turn(&w, &mut h, name, [0.0; 3]);
        } else {
            h.execute(&w, SetSetupStockSource::new(&w, name, StockSource::Own).expect("own"));
        }
        let at = corner(&w, name);
        // Turned back, that block is 40 high over A's 20: see the next test.
        let (to, top) = if via == "turn" { ([0.0, 0.0, 20.0], [0.0, 20.0, 40.0]) } else { (at, [0.0, 0.0, 12.0]) };
        assert!(near(origin(&w, name), to) && near(at, top), "{via}: {:?} {at:?}", origin(&w, name));
    }
}

/// The corner placed again where the origin went to is the user's word for
/// that place; a turn of the axes there is not. B's block of 40 is over A's
/// 20, so the return goes to that place. A file and a datum copy keep it.
#[test]
fn the_place_of_the_user_is_the_last_one_placed() {
    let quarter = [0.0, 0.0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2];
    for (how, z) in [("cell", 30.0), ("typed", 30.0), ("turned", 20.0), ("file", 20.0), ("copy", 20.0)] {
        let (mut w, mut h) = grown();
        let mut name = "B";
        let pos = Point3::new(0.0, 0.0, 30.0);
        let placed = match how {
            "cell" => Some(SetWcsOrigin::on_stock_point(&w, Some("B"), [0, 0, 2], IDENTITY_Q).expect("corner")),
            "typed" => Some(SetWcsOrigin::new(&w, Location { pos, ..Location::default() }).expect("typed")),
            "turned" => Some(SetWcsOrigin::new(&w, Location { pos, rot: quarter }).expect("turned")),
            _ => None,
        };
        if let Some(c) = placed {
            h.execute(&w, c);
        }
        if how == "copy" {
            h.execute(&w, CreateSetup::new(&w, Some("C"), Some("B")).expect("C"));
            name = "C";
        }
        h.execute(&w, SetSetupStockSource::new(&w, name, StockSource::FromPrevious).expect("carried"));
        if how == "file" {
            let dir = tempfile::tempdir().expect("a folder");
            let path = dir.path().join("placed.camcraft");
            camcraft_app::project::save(&w, &path).expect("save");
            w = new_world();
            camcraft_app::project::load(&w, &path).expect("load");
            h = History::default();
        }
        state(&w, &mut h, 40.0);
        h.execute(&w, SetSetupStockSource::new(&w, name, StockSource::Own).expect("own"));
        assert!(near(origin(&w, name), [0.0, 0.0, z]), "{how}: {:?}", origin(&w, name));
    }
}

/// The pre-read of `093658665c`: B's block gets smaller with the origin on it,
/// and smaller again while B does not read it. The corner of the first block
/// (X-10) is on nothing any more, and 11 mm off the edge that is touched.
#[test]
fn a_smaller_own_block_does_not_bring_back_the_corner_of_the_larger_one() {
    let (w, mut h) = world();
    let block = |h: &mut History, dx: f64| {
        let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx, dy: 60.0, dz: 20.0 }, at).expect("B's block"));
    };
    block(&mut h, 120.0);
    h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("B"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    assert!(near(origin(&w, "B"), [-10.0, 0.0, 20.0]), "{:?}", origin(&w, "B"));
    block(&mut h, 100.0);
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::FromPrevious).expect("carried"));
    assert!(near(origin(&w, "B"), [0.0, 0.0, 20.0]), "{:?}", origin(&w, "B"));
    block(&mut h, 98.0);
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
    assert!(near(origin(&w, "B"), [1.0, 0.0, 20.0]) && near(corner(&w, "B"), [1.0, 0.0, 20.0]), "{:?}", origin(&w, "B"));
    assert!(h.undo(&w) && near(origin(&w, "B"), [0.0, 0.0, 20.0]), "undo: {:?}", origin(&w, "B"));
}

/// The same in Z: from 30 mm to 20 and to 18. The origin is on the top that is
/// left, not 12 mm above it.
#[test]
fn a_lower_own_block_does_not_leave_the_origin_above_the_material() {
    let (w, mut h) = world();
    state(&w, &mut h, 30.0);
    h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("B"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    state(&w, &mut h, 20.0);
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::FromPrevious).expect("carried"));
    state(&w, &mut h, 18.0);
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
    assert!(near(origin(&w, "B"), [0.0, 0.0, 18.0]) && near(corner(&w, "B"), [0.0, 0.0, 18.0]), "{:?}", origin(&w, "B"));
}

/// B's block is stated larger than what A leaves, while B does not read it.
/// Its corner is off the material, so the origin goes to where the user placed
/// it, unless the corner is as near on each axis.
#[test]
fn a_larger_own_block_does_not_take_the_origin_off_the_material() {
    // (B's first length, its last length and height, the origin after).
    for (first, dx, dz, to) in [
        (100.0, 100.0, 30.0, [0.0, 0.0, 20.0]),
        (100.0, 110.0, 20.0, [0.0, 0.0, 20.0]),
        (120.0, 110.0, 20.0, [-5.0, 0.0, 20.0]),
        // Nearer in X, but 4 mm above it: that would cut too deep.
        (120.0, 110.0, 24.0, [-10.0, 0.0, 20.0]),
    ] {
        let (w, mut h) = world();
        let block = |h: &mut History, dx: f64, dz: f64| {
            let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
            h.execute(&w, SetStock::new(&w, StockShape::Box { dx, dy: 60.0, dz }, at).expect("B's block"));
        };
        block(&mut h, first, 20.0);
        h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("B"), [0, 0, 2], IDENTITY_Q).expect("corner"));
        block(&mut h, 100.0, 20.0);
        h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::FromPrevious).expect("carried"));
        block(&mut h, dx, dz);
        h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
        assert!(near(origin(&w, "B"), to), "{first} {dx} {dz}: {:?}", origin(&w, "B"));
    }
}
