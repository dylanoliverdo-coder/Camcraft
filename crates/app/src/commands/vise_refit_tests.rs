//! The part turns in the vise: numbers worked out by hand. The part is a block
//! 100 x 60 x 30 about the origin, its lowest face at Z 0.

use super::{Closed, ClosedPair, TurnInVise};
use crate::accessory::Accessory;
use crate::commands::{
    AccessoryPlacement, AlignPartToSetup, Command, CreateSetup, History, ImportModel, InsertAccessory, InsertVise, MoveFixture, SetStock, VisePlacement,
};
use crate::geometry::{Point3, cube};
use crate::schema::Location;
use crate::setup_turn::TurnPivot;
use crate::stock::StockShape;
use crate::vise::{self, ViseParams};
use crate::world::new_world;
use crate::{fixture, model, seat_check};

type World = flecs_ecs::prelude::World;
const QUARTER: [f64; 3] = [0.0, 0.0, 90.0];

/// The stock `dx` x `dy` x 30 with its middle at `x`, and the part in it, in
/// `setup` (a second one takes it over, with the part turned over).
fn job(setup: &str, (dx, dy): (f64, f64), x: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -30.0, 0.0), Point3::new(50.0, 30.0, 30.0))));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    let at = Location { pos: Point3::new(x, 0.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx, dy, dz: 30.0 }, at).expect("stock"));
    if setup != "Setup1" {
        h.execute(&world, CreateSetup::new(&world, Some(setup), None).expect("a second setup"));
        h.execute(&world, crate::commands::ActivateSetup::new(&world, Some(setup)).expect("active"));
        h.execute(&world, AlignPartToSetup::turn_by(&world, setup, [180.0, 0.0, 0.0], TurnPivot::PartCentre).expect("turned over"));
    }
    (world, h)
}

fn vise_160() -> ViseParams {
    vise::size("125 mm").expect("125 mm").half_open()
}

fn place(world: &World, h: &mut History, setup: &str) -> String {
    let cmd = InsertVise::new(world, &vise_160(), Some(setup), VisePlacement::FitStock).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

fn raise(world: &World, h: &mut History, setup: &str, vise: &str, above: f64) -> String {
    let params = Accessory::default_of("parallels").expect("parallels");
    let to = AccessoryPlacement::UnderStockInVise { vise: vise.to_owned(), above };
    let cmd = InsertAccessory::new(world, &params, Some(setup), to).expect("raised");
    let name = cmd.name().to_owned();
    h.execute(world, cmd);
    name
}

/// The place and the jaw opening, or the gap between the parallels.
fn stands(world: &World, name: &str) -> ([f64; 3], f64) {
    let e = model::find_by_name(world, name).expect("a fixture");
    let (at, def) = (model::transform_of(world, &e).expect("a place").pos, fixture::def_of(world, &e).expect("a fixture"));
    let wide = match def.accessory {
        Some(Accessory::Parallels { spacing, .. }) => spacing,
        _ => def.vise.expect("a vise").opening,
    };
    ([at.x, at.y, at.z], wide)
}

fn is(world: &World, name: &str, at: [f64; 3], wide: f64) {
    let (pos, now) = stands(world, name);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    assert!(near(now, wide) && pos.iter().zip(at).all(|(a, b)| near(*a, b)), "{name}: {pos:?} {now}, not {at:?} {wide}");
}

fn same(a: &Closed, b: &Closed) -> bool {
    let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6;
    let pair = match (&a.parallels, &b.parallels) {
        (None, None) => true,
        (Some(p), Some(q)) => p.name == q.name && (p.height - q.height).abs() < 1e-6 && near(p.gap, q.gap),
        _ => false,
    };
    a.vise == b.vise && near(a.opening, b.opening) && near(a.above, b.above) && near(a.low, b.low) && pair
}

fn seated(world: &World) {
    let found = seat_check::findings(world);
    assert!(found.is_empty(), "{found:?}");
}

/// A stock of the size of the part: Y -30 to 30 becomes -50 to 50, so the fixed
/// jaw goes from Y 30 to Y 50 and the vise opens 100.
#[test]
fn a_quarter_turn_closes_the_vise_on_the_other_sides() {
    for setup in ["Setup1", "Setup2"] {
        let (world, mut h) = job(setup, (100.0, 60.0), 0.0);
        let vise = place(&world, &mut h, setup);
        is(&world, &vise, [0.0, 30.0, 0.0], 60.0);
        let turn = TurnInVise::new(&world, setup, QUARTER, TurnPivot::PartCentre).expect("turns");
        // What the caller shows: 60 to 100, on the floor at the same height.
        let over = 30.0 - vise_160().jaw_height;
        let want = Closed { vise: vise.clone(), opening: (60.0, 100.0), above: (over, over), low: (0.0, 0.0), parallels: None };
        assert!(same(&turn.refitted()[0], &want) && turn.refitted().len() == 1 && turn.left().is_empty(), "{:?}", turn.refitted());
        is(&world, &vise, [0.0, 30.0, 0.0], 60.0); // planning moved nothing
        h.execute(&world, turn);
        is(&world, &vise, [0.0, 50.0, 0.0], 100.0);
        seated(&world);
        assert!(h.undo(&world), "one undo step");
        is(&world, &vise, [0.0, 30.0, 0.0], 60.0);
        assert!(h.redo(&world));
        is(&world, &vise, [0.0, 50.0, 0.0], 100.0);
    }
}

/// The stock goes 20 further to +X: X -50 to 70, its middle at X 10. The part
/// turns about its own middle, so the stock then goes 20 further to +Y: Y -50 to
/// 70, and its middle along the jaws is at X 0. The parallels keep their height.
#[test]
fn the_vise_and_the_parallels_follow_a_stock_that_is_not_round_the_part() {
    let (world, mut h) = job("Setup1", (120.0, 60.0), 10.0);
    let vise = place(&world, &mut h, "Setup1");
    is(&world, &vise, [10.0, 30.0, 0.0], 60.0);
    let tall = vise_160().jaw_height;
    // 6.35 mm (a quarter inch) over the jaws: the pair is as high as the jaws
    // and that, less the 30 of the stock.
    let bars = raise(&world, &mut h, "Setup1", &vise, 6.35);
    let under = tall + 6.35 - 30.0;
    let Some(Accessory::Parallels { thickness, .. }) = Accessory::default_of("parallels") else { panic!("parallels") };
    is(&world, &vise, [10.0, 30.0, -under], 60.0);
    is(&world, &bars, [10.0, 0.0, -under], 60.0 - 2.0 * thickness);
    seated(&world);
    let turn = TurnInVise::new(&world, "Setup1", QUARTER, TurnPivot::PartCentre).expect("turns");
    let pair = ClosedPair { name: bars.clone(), height: under, gap: (60.0 - 2.0 * thickness, 120.0 - 2.0 * thickness) };
    let want = Closed { vise: vise.clone(), opening: (60.0, 120.0), above: (6.35, 6.35), low: (0.0, 0.0), parallels: Some(pair) };
    assert!(same(&turn.refitted()[0], &want), "{:?}", turn.refitted());
    h.execute(&world, turn);
    is(&world, &vise, [0.0, 70.0, -under], 120.0);
    is(&world, &bars, [0.0, 10.0, -under], 120.0 - 2.0 * thickness);
    seated(&world);
    assert!(h.undo(&world));
    is(&world, &vise, [10.0, 30.0, -under], 60.0);
    is(&world, &bars, [10.0, 0.0, -under], 60.0 - 2.0 * thickness);
}

/// A vise with stamped or stepped jaws holds 3 mm or less: that is right, nothing is
/// said of it, and it turns with the part. It stands round the middle, so its place
/// does not change.
#[test]
fn a_small_grip_is_no_reason_to_refuse_or_to_warn() {
    for deep in [3.0, 1.5, 0.5] {
        let (world, mut h) = job("Setup1", (100.0, 60.0), 0.0);
        let cmd = InsertVise::new(&world, &super::grip_step(deep), Some("Setup1"), VisePlacement::FitStock).expect("fits");
        let vise = cmd.name().to_owned();
        h.execute(&world, cmd);
        is(&world, &vise, [0.0, 0.0, 0.0], 60.0);
        seated(&world);
        let turn = TurnInVise::new(&world, "Setup1", QUARTER, TurnPivot::PartCentre).expect("turns");
        assert!((turn.refitted()[0].above.1 - (30.0 - deep)).abs() < 1e-6, "{:?}", turn.refitted());
        h.execute(&world, turn);
        is(&world, &vise, [0.0, 0.0, 0.0], 100.0);
        seated(&world);
    }
}

/// An opening that the user typed is not written over by a turn.
#[test]
fn a_typed_opening_stops_the_turn() {
    let (world, mut h) = job("Setup1", (100.0, 60.0), 0.0);
    let vise = place(&world, &mut h, "Setup1");
    h.execute(&world, crate::commands::SetVise::opening(&world, &vise, 75.0).expect("typed"));
    let why = TurnInVise::new(&world, "Setup1", QUARTER, TurnPivot::PartCentre).err().expect("refused").to_string();
    assert!(why.contains("open 75.000 mm") && why.contains("60.000 mm") && why.contains("open it to the stock"), "{why}");
    is(&world, &vise, [0.0, 30.0, 0.0], 75.0);
}

/// The part turned over in the vise: the stock goes 2 further up than the part,
/// Z 0 to 32, so it reaches from Z -2 to 30 after the turn.
#[test]
fn the_part_turned_over_takes_the_vise_with_its_lowest_face() {
    let (world, mut h) = job("Setup1", (100.0, 60.0), 0.0);
    let stock = SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 60.0, dz: 32.0 }, Location::default()).expect("stock");
    h.execute(&world, stock);
    let vise = place(&world, &mut h, "Setup1");
    let turn = TurnInVise::new(&world, "Setup1", [180.0, 0.0, 0.0], TurnPivot::PartCentre).expect("turns over");
    h.execute(&world, turn);
    is(&world, &vise, [0.0, 30.0, -2.0], 60.0);
    seated(&world);
}

#[test]
fn a_turn_that_cannot_be_right_is_refused_and_changes_nothing() {
    // 180 long: the vise opens 160.
    let (world, mut h) = job("Setup1", (180.0, 60.0), 0.0);
    let vise = place(&world, &mut h, "Setup1");
    let why = |world: &World| TurnInVise::new(world, "Setup1", QUARTER, TurnPivot::PartCentre).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why(&world).contains("cannot hold the new stock") && why(&world).contains("160.000"), "{}", why(&world));
    is(&world, &vise, [0.0, 30.0, 0.0], 60.0);
    let (_, stock) = (0, model::stock_world_aabb_for(&world, Some("Setup1")).expect("stock"));
    assert!((stock.max.x - 90.0).abs() < 1e-9, "the stock did not turn");

    // The vise stands 5 off the stock: nothing says where it goes.
    let (world, mut h) = job("Setup1", (100.0, 60.0), 0.0);
    let vise = place(&world, &mut h, "Setup1");
    let off = Location { pos: Point3::new(0.0, 35.0, 0.0), ..Location::default() };
    h.execute(&world, MoveFixture::locating(&world, &vise, off).expect("moved"));
    let why = TurnInVise::new(&world, "Setup1", QUARTER, TurnPivot::PartCentre).err().expect("refused").to_string();
    assert!(why.contains(&vise) && why.contains("a jaw stands 5.000 mm off the stock"), "{why}");
}

/// Other steel does not move, and is named; so is a vise that holds nothing.
#[test]
fn other_steel_stays_and_is_named() {
    let (world, mut h) = job("Setup1", (100.0, 60.0), 0.0);
    let vise = place(&world, &mut h, "Setup1");
    let block = Accessory::Block { length: 20.0, width: 20.0, height: 20.0 };
    let far = Location { pos: Point3::new(400.0, 0.0, 0.0), ..Location::default() };
    let cmd = InsertAccessory::new(&world, &block, Some("Setup1"), AccessoryPlacement::At(far)).expect("block");
    let block = cmd.name().to_owned();
    h.execute(&world, cmd);
    let spare = InsertVise::new(&world, &vise_160(), Some("Setup1"), VisePlacement::At(Location { pos: Point3::new(-600.0, 0.0, 0.0), ..Location::default() })).expect("spare");
    let spare_name = spare.name().to_owned();
    h.execute(&world, spare);
    let turn = TurnInVise::new(&world, "Setup1", QUARTER, TurnPivot::PartCentre).expect("turns");
    assert_eq!(turn.refitted().iter().map(|c| c.vise.clone()).collect::<Vec<_>>(), [vise]);
    let mut left = turn.left().to_vec();
    left.sort();
    let mut want = vec![block, spare_name.clone()];
    want.sort();
    assert_eq!(left, want);
    turn.apply(&world);
    assert!((stands(&world, &spare_name).0[0] + 600.0).abs() < 1e-9);
}

/// Steel in the vise that does not turn with the part, a vise on the grid of a plate,
/// and a tilted vise: refused, each by its name.
#[test]
fn what_cannot_turn_with_the_part_is_refused_by_name() {
    use crate::plate::mount::{MountAt, PlateMount};
    let why = |world: &World| TurnInVise::new(world, "Setup1", QUARTER, TurnPivot::PartCentre).err().map(|e| e.to_string()).unwrap_or_default();
    let (world, mut h) = job("Setup1", (100.0, 60.0), 0.0);
    let vise = place(&world, &mut h, "Setup1");
    let block = Accessory::Block { length: 10.0, width: 10.0, height: 5.0 };
    let cmd = InsertAccessory::new(&world, &block, Some("Setup1"), AccessoryPlacement::At(Location::default())).expect("block");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert!(why(&world).contains(&format!("'{name}' stands in '{vise}'")), "{}", why(&world));

    let (world, mut h) = job("Setup1", (100.0, 60.0), 0.0);
    let vise = place(&world, &mut h, "Setup1");
    let e = model::find_by_name(&world, &vise).expect("there");
    let mut def = fixture::def_of(&world, &e).expect("a fixture");
    def.plate.mount = Some(PlateMount { plate: "P".into(), at: MountAt::Hole("C3".into()), yaw_deg: 0.0 });
    e.entity_view(&world).set(def);
    assert!(why(&world).contains("on the grid of a plate"), "{}", why(&world));

    let (world, mut h) = job("Setup1", (100.0, 60.0), 0.0);
    let vise = place(&world, &mut h, "Setup1");
    let tilted = Location { pos: Point3::new(0.0, 30.0, 0.0), rot: crate::geometry::quat_from_axis_angle(0, 0.2) };
    h.execute(&world, MoveFixture::locating(&world, &vise, tilted).expect("moved"));
    assert!(why(&world).contains("is tilted"), "{}", why(&world));
}

/// A stock from a model with a foot 40 wide and 5 high under a body 60 wide: on
/// parallels at the jaws the body lies at Z 5, and the foot hangs between them. Turned
/// a quarter, the ends of the foot come over the parallels, so the part would stand 5
/// higher: refused.
#[test]
fn a_part_that_would_lie_at_another_height_is_refused() {
    let (world, mut h) = job("Setup1", (100.0, 60.0), 0.0);
    let p = Point3::new;
    let ring = [(-20.0, 0.0), (20.0, 0.0), (20.0, 5.0), (30.0, 5.0), (30.0, 30.0), (-30.0, 30.0), (-30.0, 5.0), (-20.0, 5.0)];
    let mut t = Vec::new();
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let (a0, a1, b0, b1) = (p(-50.0, a.0, a.1), p(50.0, a.0, a.1), p(-50.0, b.0, b.1), p(50.0, b.0, b.1));
        t.extend([crate::geometry::Triangle::new(a0, b1, a1), crate::geometry::Triangle::new(a0, b0, b1)]);
    }
    for (a, b, c) in [(0, 1, 2), (0, 2, 7), (6, 7, 2), (6, 2, 3), (6, 3, 4), (6, 4, 5)] {
        let at = |x: f64, i: usize| p(x, ring[i].0, ring[i].1);
        t.extend([crate::geometry::Triangle::new(at(50.0, a), at(50.0, b), at(50.0, c)), crate::geometry::Triangle::new(at(-50.0, a), at(-50.0, c), at(-50.0, b))]);
    }
    h.execute(&world, ImportModel::from_mesh("tee", crate::geometry::Mesh::from_facets(t)));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "tee".into() }, Location::default()).expect("stock"));
    let (high, floor) = (10.0, -5.0);
    let open = vise_160().with_opening(60.0);
    let cmd = InsertVise::new(&world, &open, Some("Setup1"), VisePlacement::At(Location { pos: p(0.0, 30.0, floor), ..Location::default() })).expect("vise");
    let vise = cmd.name().to_owned();
    h.execute(&world, cmd);
    let bars = Accessory::Parallels { height: high, thickness: 3.0, length: 100.0, spacing: 54.0 };
    let at = Location { pos: p(0.0, 0.0, floor), ..Location::default() };
    let cmd = InsertAccessory::new(&world, &bars, Some("Setup1"), AccessoryPlacement::At(at)).expect("bars");
    let bars = cmd.name().to_owned();
    h.execute(&world, cmd);
    // As parallels that CamCraft made for this vise.
    use crate::vise_print::Marks;
    Marks::of_steel(&world, &vise, &bars).and(Marks::of_vise(&world, &vise, false)).write(&world, true);
    seated(&world);
    let why = TurnInVise::new(&world, "Setup1", QUARTER, TurnPivot::PartCentre).err().expect("refused").to_string();
    assert!(why.contains("5.000 mm higher or lower"), "{why}");
    is(&world, &vise, [0.0, 30.0, floor], 60.0);
}

/// A vise that somebody slid 12 mm along its jaws keeps that place against the middle
/// of the stock. A spare vise, with nothing in it, stays and stops nothing.
#[test]
fn a_vise_beside_the_middle_stays_beside_it_and_a_spare_one_stays() {
    let (world, mut h) = job("Setup1", (100.0, 60.0), 0.0);
    let vise = place(&world, &mut h, "Setup1");
    h.execute(&world, MoveFixture::new(&world, &vise, Location { pos: Point3::new(12.0, 30.0, 0.0), ..Location::default() }).expect("slides"));
    // Beside the stock across its jaws: they look along the stock and hold nothing.
    let far = Location { pos: Point3::new(0.0, 900.0, 0.0), ..Location::default() };
    let cmd = InsertVise::new(&world, &vise_160(), Some("Setup1"), VisePlacement::At(far)).expect("a spare one");
    let spare = cmd.name().to_owned();
    h.execute(&world, cmd);
    let turn = TurnInVise::new(&world, "Setup1", QUARTER, TurnPivot::PartCentre).expect("turns");
    assert_eq!(turn.left(), std::slice::from_ref(&spare));
    h.execute(&world, turn);
    is(&world, &vise, [12.0, 50.0, 0.0], 100.0);
    assert!((stands(&world, &spare).0[1] - 900.0).abs() < 1e-9);
}
