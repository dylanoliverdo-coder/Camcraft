//! The vise goes with a changed stock: numbers worked out by hand. The stock is
//! 100 x 60 x 30 on Z 0; a 125 mm vise holds it, its fixed jaw at Y 30.

use super::StockInVise;
use crate::accessory::Accessory;
use crate::commands::{
    AccessoryPlacement, Command, CreateSetup, DeleteFixture, History, InsertAccessory, InsertVise, MoveFixture, SeatFixture, SetStock, SetVise, VisePlacement,
};
use crate::geometry::Point3;
use crate::schema::{FixtureDef, Location};
use crate::seat_check::{self, Level};
use crate::stock::StockShape;
use crate::world::new_world;
use crate::vise_print::Fit;
use crate::{fixture, model, project, vise};

type World = flecs_ecs::prelude::World;

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), ..Location::default() }
}

fn stock(world: &World, (dx, dy, dz): (f64, f64, f64), to: Location) -> SetStock {
    SetStock::new(world, StockShape::Box { dx, dy, dz }, to).expect("stock")
}

fn job(place: VisePlacement) -> (World, History, String) {
    let (world, mut h) = (new_world(), History::default());
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, stock(&world, (100.0, 60.0, 30.0), at(0.0, 0.0, 0.0)));
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(60.0);
    let cmd = InsertVise::new(&world, &p, Some("Setup1"), place).expect("vise");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    (world, h, name)
}

fn follow(world: &World, h: &mut History, size: (f64, f64, f64), to: Location) -> Vec<(String, String)> {
    let cmd = StockInVise::new(world, Some("Setup1"), stock(world, size, to));
    let stayed = cmd.stayed().to_vec();
    h.execute(world, cmd);
    stayed
}

fn def(world: &World, name: &str) -> FixtureDef {
    fixture::def_of(world, &model::find_by_name(world, name).expect("there")).expect("a fixture")
}

/// The place of the vise and its opening.
fn stands(world: &World, name: &str) -> [f64; 4] {
    let p = model::transform_of(world, &model::find_by_name(world, name).expect("there")).expect("placed").pos;
    [p.x, p.y, p.z, def(world, name).vise.expect("a vise").opening]
}

fn is(world: &World, name: &str, want: [f64; 4]) {
    let now = stands(world, name);
    assert!(now.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6), "{now:?}, not {want:?}");
}

fn holds(world: &World) -> usize {
    seat_check::findings(world).iter().filter(|f| f.level == Level::Hold).count()
}

#[test]
fn a_fitted_vise_goes_with_the_stock_and_back_with_one_undo() {
    let (world, mut h, vise) = job(VisePlacement::FitStock);
    is(&world, &vise, [0.0, 30.0, 0.0, 60.0]);
    // Wider by 20, its middle at X 10 and Y 5, its underside at Z -2.
    assert!(follow(&world, &mut h, (100.0, 80.0, 40.0), at(10.0, 5.0, -2.0)).is_empty());
    is(&world, &vise, [10.0, 45.0, -2.0, 80.0]);
    assert_eq!(holds(&world), 0, "{:?}", seat_check::findings(&world));
    assert!(Fit::stands(&world, &vise), "the next change takes it along too");
    assert!(h.undo(&world));
    is(&world, &vise, [0.0, 30.0, 0.0, 60.0]);
    assert_eq!(holds(&world), 0);
    assert!(h.redo(&world));
    is(&world, &vise, [10.0, 45.0, -2.0, 80.0]);
}

#[test]
fn the_parallels_go_with_it_and_keep_their_height() {
    let (world, mut h, vise) = job(VisePlacement::FitStock);
    let params = Accessory::default_of("parallels").expect("parallels");
    let cmd = InsertAccessory::new(&world, &params, Some("Setup1"), AccessoryPlacement::UnderStockInVise { vise: vise.clone(), above: 20.0 }).expect("raised");
    let bars = cmd.name().to_owned();
    h.execute(&world, cmd);
    let (low, high) = (stands(&world, &vise)[2], |w: &World| match def(w, &bars).accessory {
        Some(Accessory::Parallels { height, thickness, spacing, .. }) => (height, spacing + 2.0 * thickness),
        _ => (0.0, 0.0),
    });
    let was = high(&world);
    assert!(low < -1.0 && (was.1 - 60.0).abs() < 1e-6, "{low} {was:?}");
    assert!(follow(&world, &mut h, (100.0, 70.0, 30.0), at(0.0, 0.0, 3.0)).is_empty());
    is(&world, &vise, [0.0, 35.0, low + 3.0, 70.0]);
    assert!((high(&world).0 - was.0).abs() < 1e-9 && (high(&world).1 - 70.0).abs() < 1e-6, "{:?}", high(&world));
    assert_eq!(holds(&world), 0, "{:?}", seat_check::findings(&world));
}

/// By position, or moved by the user: it stays, and the post is held.
#[test]
fn a_vise_that_the_user_placed_stays_and_is_held() {
    for moved in [false, true] {
        let place = if moved { VisePlacement::FitStock } else { VisePlacement::At(at(0.0, 30.0, 0.0)) };
        let (world, mut h, vise) = job(place);
        if moved {
            h.execute(&world, MoveFixture::new(&world, &vise, at(5.0, 30.0, 0.0)).expect("moves"));
        }
        assert!(!Fit::stands(&world, &vise), "{moved}");
        assert_eq!(holds(&world), 0, "it stands right: {:?}", seat_check::findings(&world));
        let was = stands(&world, &vise);
        assert!(follow(&world, &mut h, (100.0, 80.0, 30.0), at(0.0, 0.0, 0.0)).is_empty(), "nobody asked it to go along");
        is(&world, &vise, was);
        assert_eq!(holds(&world), 1);
        // Seated by CamCraft it is a fitted one, and goes with the next change.
        h.execute(&world, SeatFixture::new(&world, &vise).expect("seats"));
        assert!(Fit::stands(&world, &vise) && holds(&world) == 0);
        assert!(follow(&world, &mut h, (100.0, 70.0, 30.0), at(0.0, 0.0, 0.0)).is_empty());
        assert!((stands(&world, &vise)[3] - 70.0).abs() < 1e-6);
        assert!(h.undo(&world) && h.undo(&world));
        assert!(!Fit::stands(&world, &vise), "the undo of the seat takes the mark back");
        if moved {
            assert!(h.undo(&world) && h.undo(&world));
            assert!(Fit::stands(&world, &vise), "and the undo of the move gives it back");
        }
    }
}

/// A vise that was only too low is a fitted one too, once it is seated.
#[test]
fn a_seat_that_only_goes_up_marks_the_vise() {
    let (world, mut h, vise) = job(VisePlacement::At(at(0.0, 30.0, -4.0)));
    assert_eq!(holds(&world), 1);
    h.execute(&world, SeatFixture::new(&world, &vise).expect("seats"));
    is(&world, &vise, [0.0, 30.0, 0.0, 60.0]);
    assert!(Fit::stands(&world, &vise));
    assert!(follow(&world, &mut h, (100.0, 70.0, 30.0), at(0.0, 0.0, 0.0)).is_empty());
    is(&world, &vise, [0.0, 35.0, 0.0, 70.0]);
    assert!(h.undo(&world) && h.undo(&world));
    is(&world, &vise, [0.0, 30.0, -4.0, 60.0]);
    assert!(!Fit::stands(&world, &vise), "the undo of the seat takes the mark back");
}

/// Two vises on one stock: the one that CamCraft placed goes, the one by position stays.
#[test]
fn only_the_fitted_one_of_two_goes_along() {
    let (world, mut h, vise) = job(VisePlacement::FitStock);
    assert!(follow(&world, &mut h, (300.0, 60.0, 30.0), at(0.0, 0.0, 0.0)).is_empty());
    // It has the last 12 mm of the bar, X 138 to 150.
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(60.0);
    let cmd = InsertVise::new(&world, &p, Some("Setup1"), VisePlacement::At(at(200.0, 30.0, 0.0))).expect("a second vise");
    let other = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert_eq!(follow(&world, &mut h, (300.0, 80.0, 30.0), at(0.0, 0.0, 0.0)), []);
    is(&world, &vise, [0.0, 40.0, 0.0, 80.0]);
    is(&world, &other, [200.0, 30.0, 0.0, 60.0]);
}

/// The place form, applied with the numbers that stand there: the user placed it.
#[test]
fn a_place_that_does_not_change_is_a_placement_of_the_user() {
    for turn in [0.0, 90.0, 270.0] {
        let (world, mut h, vise) = job(VisePlacement::FitStockTurned(turn));
        let here = model::transform_of(&world, &model::find_by_name(&world, &vise).expect("there")).expect("placed");
        h.execute(&world, MoveFixture::new(&world, &vise, here).expect("the same place"));
        assert!(!Fit::stands(&world, &vise), "{turn}");
        assert!(h.undo(&world) && Fit::stands(&world, &vise), "{turn}: undone");
    }
}

/// An opening that the user typed stays. Under a stock that the vise cannot hold it stays
/// too, with its reason. The stock changes, and the post is held.
#[test]
fn the_stock_is_never_refused_for_a_vise() {
    let (world, mut h, vise) = job(VisePlacement::FitStock);
    h.execute(&world, SetVise::opening(&world, &vise, 66.0).expect("opens"));
    assert!(follow(&world, &mut h, (100.0, 50.0, 30.0), at(0.0, 0.0, 0.0)).is_empty(), "it is the user's own now");
    is(&world, &vise, [0.0, 30.0, 0.0, 66.0]);
    assert_eq!(holds(&world), 1);

    let (world, mut h, vise) = job(VisePlacement::FitStock);
    let stayed = follow(&world, &mut h, (100.0, 900.0, 30.0), at(0.0, 0.0, 0.0));
    assert!(stayed.len() == 1 && stayed[0].1.contains("cannot hold"), "{stayed:?}");
    is(&world, &vise, [0.0, 30.0, 0.0, 60.0]);
    let wide = model::stock_world_aabb_for(&world, Some("Setup1")).expect("a stock");
    assert!((wide.max.y - wide.min.y - 900.0).abs() < 1e-6, "the stock is the user's");
    assert_eq!(holds(&world), 1);
}

/// Jaws with a grip step hold 3 mm: the vise goes along, and nothing is held.
#[test]
fn a_small_grip_goes_with_the_stock() {
    let (world, mut h, old) = job(VisePlacement::FitStock);
    h.execute(&world, DeleteFixture::new(&world, &old).expect("gone"));
    let cmd = InsertVise::new(&world, &super::super::vise_refit::grip_step(3.0), Some("Setup1"), VisePlacement::FitStock).expect("fits");
    let name = cmd.name().to_owned();
    h.execute(&world, cmd);
    assert!(follow(&world, &mut h, (90.0, 64.0, 25.0), at(0.0, 0.0, 1.0)).is_empty());
    is(&world, &name, [0.0, 0.0, 1.0, 64.0]);
    assert!(seat_check::findings(&world).is_empty(), "{:?}", seat_check::findings(&world));
}

/// Take each `key` out of `v`; was there one?
fn drop_key(v: &mut serde_json::Value, key: &str) -> bool {
    match v {
        serde_json::Value::Object(m) => m.remove(key).is_some() | m.values_mut().fold(false, |any, v| drop_key(v, key) | any),
        serde_json::Value::Array(a) => a.iter_mut().fold(false, |any, v| drop_key(v, key) | any),
        _ => false,
    }
}

/// The mark is saved. A file without it opens with a vise that stays.
#[test]
fn the_mark_is_in_the_file() {
    let (world, _h, vise) = job(VisePlacement::FitStock);
    let text = project::save_text(&world).expect("saved");
    let open = |t: &str| {
        let world = new_world();
        project::open(&world, t).expect("opens");
        Fit::stands(&world, &vise)
    };
    assert!(open(&text));
    let mut older: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert!(drop_key(&mut older, "fitted"), "one key in the file: {text}");
    assert!(!open(&older.to_string()));
}

/// A change that is planned and not run leaves the document as it was.
#[test]
fn a_plan_changes_nothing() {
    let (world, _h, vise) = job(VisePlacement::FitStock);
    let cmd = StockInVise::new(&world, Some("Setup1"), stock(&world, (100.0, 80.0, 30.0), at(0.0, 0.0, 0.0)));
    assert_eq!(cmd.closed().len(), 1);
    let block = model::stock_world_aabb_for(&world, Some("Setup1")).expect("a stock");
    assert!((block.max.y - 30.0).abs() < 1e-9, "the stock is as it was: {block:?}");
    is(&world, &vise, [0.0, 30.0, 0.0, 60.0]);
    cmd.apply(&world);
    cmd.invert(&world);
    is(&world, &vise, [0.0, 30.0, 0.0, 60.0]);
}
