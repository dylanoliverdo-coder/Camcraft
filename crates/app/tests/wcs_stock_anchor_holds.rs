//! #8281, the review of `a5ca811feb`: the #317 rule. A turn, a link or a
//! deleted setup changes which stock a setup reads, and an anchor counts on
//! the setup as the command leaves it. The step that changes the stock puts
//! the origin on the same point of the stock that the setup reads from now.
//! Provenance: our own fixtures over our own WCS, setup and stock commands.
//!
//! Gate map (#8281): covers app::setup_rehold (Rehold), app::wcs_stock_anchor
//! (counts), app::commands::wcs_follow_stock (goes_to),
//! app::commands::setup_align, setup_relative, setup_stock, setup_delete
//! (the origins they carry), app::wcs_origin_watch (moved, stayed).
//! Lane shape (M4.4): all tests here run in seconds.

use camcraft_app::commands::{
    ActivateSetup, AlignPartToSetup, CreateSetup, DeleteSetup, History, ImportModel, MoveModel, SetSetupRelative, SetSetupStockSource, SetStock,
    SetWcsOrigin,
};
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::schema::Location;
use camcraft_app::setup_rehold::Rehold;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::wcs_origin_watch::OriginWatch;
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

/// The turn makes B take what A leaves: its origin goes to the same point of
/// that stock, and with each later turn of B. Two quarter turns that bring
/// the block back bring the origin back. A change of B's own block, which it
/// does not read, moves nothing and says nothing.
#[test]
fn a_turned_setup_stands_on_the_carried_stock_through_each_turn() {
    let (w, mut h) = world();
    let start = origin(&w, "B");
    for deg in [[90.0, 0.0, 0.0], [90.0, 0.0, 90.0], [0.0, 90.0, 0.0]] {
        let watch = OriginWatch::take(&w);
        turn(&w, &mut h, "B", deg);
        assert_eq!(setup_stock::effective(&w, "B"), Some(StockSource::FromPrevious), "another hold");
        assert!(near(origin(&w, "B"), carried(&w)) && !near(carried(&w), start), "{deg:?}: {:?} {:?}", origin(&w, "B"), carried(&w));
        assert_eq!(watch.moved_words(&w).len(), 1, "{deg:?}: named: {:?}", watch.notes(&w));
        let (before, watch) = (origin(&w, "B"), OriginWatch::take(&w));
        let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 120.0, dy: 130.0, dz: 140.0 + deg[1] }, at).expect("own block"));
        assert!(near(origin(&w, "B"), before), "{deg:?}: B does not read its own block: {:?}", origin(&w, "B"));
        assert_eq!(watch.notes(&w), Vec::<String>::new(), "no origin went off a point that counts");
    }
    h.execute(&w, SetSetupRelative::link(&w, "B", "A", [0.0; 3]).expect("back into A's hold, linked"));
    assert_eq!(setup_stock::effective(&w, "B"), Some(StockSource::FromPrevious), "linked");
    assert!(near(origin(&w, "B"), start), "the material stands as at the start: {:?}", origin(&w, "B"));
}

#[test]
fn a_turn_of_a_setup_with_its_own_stock_picked_carries_its_origin() {
    let (w, mut h) = world();
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
    h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("B"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    let before = origin(&w, "B");
    turn(&w, &mut h, "B", [0.0, 90.0, 0.0]);
    assert!(!near(origin(&w, "B"), before) && near(origin(&w, "B"), corner(&w, "B")), "{:?} {:?}", origin(&w, "B"), corner(&w, "B"));
}

/// B's own block grown to 30 mm: its origin goes to that corner.
fn grown() -> (World, History) {
    let (w, mut h) = world();
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, at).expect("grow B"));
    assert!(near(origin(&w, "B"), [0.0, 0.0, 30.0]), "{:?}", origin(&w, "B"));
    (w, h)
}

/// Each command that makes B take the carried stock, after B's origin went
/// with its own block: the origin goes onto A's block as B holds it now, the
/// watch names it, and one undo puts it back at Z30.
#[test]
fn a_turn_or_a_link_brings_a_drifted_origin_onto_the_carried_block() {
    let quarter = [90.0, 0.0, 0.0];
    for how in ["turn B", "turn A", "link", "link and turn"] {
        let (w, mut h) = grown();
        let watch = OriginWatch::take(&w);
        match how {
            "turn B" => turn(&w, &mut h, "B", quarter),
            "turn A" => turn(&w, &mut h, "A", quarter),
            "link" => h.execute(&w, SetSetupRelative::link(&w, "B", "A", [0.0; 3]).expect("link")),
            _ => h.execute(&w, SetSetupRelative::link(&w, "B", "A", quarter).expect("link")),
        }
        assert_eq!(setup_stock::effective(&w, "B"), Some(StockSource::FromPrevious), "{how}");
        assert!(near(origin(&w, "B"), carried(&w)), "{how}: {:?} {:?}", origin(&w, "B"), carried(&w));
        assert_eq!(near(carried(&w), [0.0, 0.0, 20.0]), !["turn B", "link and turn"].contains(&how), "{how}: {:?}", carried(&w));
        let said = "moved with the stock from X0.000 Y0.000 Z30.000";
        assert!(watch.notes(&w).iter().any(|n| n.contains(said)), "{how}: {:?}", watch.notes(&w));
        assert!(h.undo(&w) && near(origin(&w, "B"), [0.0, 0.0, 30.0]), "{how}: undo: {:?}", origin(&w, "B"));
    }
}

/// A turn of a setup on the carried stock leaves an origin that is not on
/// that stock's point.
#[test]
fn a_turn_on_the_carried_stock_leaves_an_origin_off_its_point() {
    let (w, mut h) = world();
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    let e = setup::wcs_entity(&w, Some("B")).expect("WCS");
    model::set_transform(&w, &e, Location { pos: Point3::new(3.0, 4.0, 5.0), ..Location::default() });
    turn(&w, &mut h, "B", [0.0, 90.0, 0.0]);
    assert!(near(origin(&w, "B"), [3.0, 4.0, 5.0]), "{:?}", origin(&w, "B"));
}

/// The setup between goes: B stood in its hold on its own stock, and now
/// takes what A leaves.
#[test]
fn a_deleted_setup_between_brings_a_drifted_origin_onto_the_carried_block() {
    let (w, mut h) = world();
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    h.execute(&w, CreateSetup::new(&w, Some("C"), Some("B")).expect("C"));
    assert_eq!(setup_stock::effective(&w, "C"), Some(StockSource::Own), "B's hold");
    h.execute(&w, SetWcsOrigin::on_stock_point(&w, Some("C"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 90.0, dy: 40.0, dz: 100.0 }, at).expect("another block"));
    let own = origin(&w, "C");
    h.execute(&w, DeleteSetup::new(&w, "B").expect("delete B"));
    assert_eq!(setup_stock::effective(&w, "C"), Some(StockSource::FromPrevious));
    let (_, block, _) = setup_stock::carried_origin_stock(&w, Some("C")).expect("A's block");
    assert!(near(origin(&w, "C"), wcs_stock_anchor::point(&block, [0, 0, 2])), "{:?} on {block:?}", origin(&w, "C"));
    assert!(!near(origin(&w, "C"), own) && h.undo(&w) && near(origin(&w, "C"), own), "undo: {:?}", origin(&w, "C"));
}

/// Three setups: B takes what A leaves, and C takes what B leaves. C's
/// drifted origin goes onto A's block, the one the material is cut from,
/// not onto the block that B does not read either.
#[test]
fn a_chain_of_carried_setups_stands_on_the_first_block() {
    let (w, mut h) = world();
    h.execute(&w, CreateSetup::new(&w, Some("C"), Some("A")).expect("C"));
    let grow = |w: &World, h: &mut History, name: &str, dz: f64| {
        if setup::active(w).as_deref() != Some(name) {
            h.execute(w, ActivateSetup::new(w, Some(name)).expect("activate"));
        }
        let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
        h.execute(w, SetStock::new(w, StockShape::Box { dx: 100.0, dy: 60.0, dz }, at).expect("grow"));
    };
    grow(&w, &mut h, "C", 30.0);
    grow(&w, &mut h, "B", 40.0);
    for name in ["B", "C"] {
        h.execute(&w, SetSetupStockSource::new(&w, name, StockSource::FromPrevious).expect("carried"));
        assert!(near(origin(&w, name), [0.0, 0.0, 20.0]), "{name}: {:?}", origin(&w, name));
    }
}

/// An origin that a raw write moved off its anchored point is the user's:
/// taking the carried stock leaves it.
#[test]
fn an_origin_off_its_point_stays_when_the_stock_source_changes() {
    let (w, mut h) = grown();
    let e = setup::wcs_entity(&w, Some("B")).expect("WCS");
    model::set_transform(&w, &e, Location { pos: Point3::new(3.0, 4.0, 5.0), ..Location::default() });
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::FromPrevious).expect("carried"));
    assert!(near(origin(&w, "B"), [3.0, 4.0, 5.0]), "{:?}", origin(&w, "B"));
}

/// B takes what A leaves, so a change of A's block takes B's origin along,
/// a move of the part too; one undo brings it back. An origin that is off
/// that block's point stays.
#[test]
fn a_change_of_the_carried_block_carries_the_origin() {
    for off in [false, true] {
        for deg in [[0.0; 3], [180.0, 0.0, 0.0]] {
            let (w, mut h) = world();
            h.execute(&w, SetSetupRelative::link(&w, "B", "A", deg).expect("link"));
            if off {
                let e = setup::wcs_entity(&w, Some("B")).expect("WCS");
                model::set_transform(&w, &e, Location { pos: Point3::new(3.0, 4.0, 5.0), ..Location::default() });
            }
            h.execute(&w, ActivateSetup::new(&w, Some("A")).expect("A"));
            let before = origin(&w, "B");
            let at = Location { pos: Point3::new(50.0, 30.0, -4.0), ..Location::default() };
            let shape = StockShape::Box { dx: 120.0, dy: 60.0, dz: 30.0 };
            let watch = OriginWatch::take(&w);
            h.execute(&w, SetStock::new(&w, shape, at).expect("grow A"));
            assert_eq!(watch.moved_words(&w).len(), if off { 1 } else { 2 }, "{off} {deg:?}: A's, and B's: {:?}", watch.notes(&w));
            let want = if off { before } else { carried(&w) };
            assert!(near(origin(&w, "B"), want), "{off} {deg:?}: {:?} {want:?}", origin(&w, "B"));
            assert_eq!(near(want, before), off, "{off} {deg:?}: the point moved");
            assert!(h.undo(&w) && near(origin(&w, "B"), before), "{off} {deg:?}: undo");
            h.execute(&w, MoveModel::new(&w, "part", Location { pos: Point3::new(7.0, 3.0, 2.0), ..Location::default() }).expect("move"));
            let want = if off { before } else { carried(&w) };
            assert!(near(origin(&w, "B"), want) && near(want, before) == off, "{off} {deg:?}: part move: {:?} {want:?}", origin(&w, "B"));
        }
    }
}

/// B, linked to A with its own stock picked, turns with A and its block is
/// re-fitted: its origin goes with that block.
#[test]
fn a_linked_setup_on_its_own_stock_goes_with_its_block_when_the_parent_turns() {
    let (w, mut h) = world();
    h.execute(&w, SetSetupRelative::link(&w, "B", "A", [0.0; 3]).expect("link"));
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
    let before = origin(&w, "B");
    turn(&w, &mut h, "A", [90.0, 0.0, 0.0]);
    assert!(near(origin(&w, "B"), corner(&w, "B")) && !near(origin(&w, "B"), before), "{:?} {:?}", origin(&w, "B"), corner(&w, "B"));
}

/// A link that turns B back into A's hold leaves it on the carried stock:
/// the origin stays on A's lower block, and does not go back to B's own.
#[test]
fn a_link_with_a_turn_into_the_hold_keeps_the_carried_stock() {
    let (w, mut h) = world();
    h.execute(&w, ActivateSetup::new(&w, Some("A")).expect("A"));
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 18.0 }, at).expect("A's block"));
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    h.execute(&w, SetSetupRelative::link(&w, "B", "A", [0.0; 3]).expect("link"));
    assert!(near(origin(&w, "B"), [0.0, 0.0, 18.0]), "{:?}", origin(&w, "B"));
}

/// B and C take the carried stock in two holds and share a WCS: no one
/// place is right for both, so a change of A's block leaves it.
#[test]
fn a_shared_wcs_on_the_carried_stock_stays() {
    let (w, mut h) = world();
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::FromPrevious).expect("carried"));
    h.execute(&w, CreateSetup::new(&w, Some("C"), None).expect("C"));
    turn(&w, &mut h, "C", [90.0, 0.0, 0.0]);
    let mut def = setup::def_of(&w, "C").expect("a setup");
    def.wcs = setup::wcs_entity_name(&w, Some("B"));
    model::find_by_name(&w, "C").expect("C").entity_view(&w).set(def);
    let before = origin(&w, "B");
    h.execute(&w, ActivateSetup::new(&w, Some("A")).expect("A"));
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, at).expect("grow A"));
    assert!(near(origin(&w, "B"), before), "{:?}", origin(&w, "B"));
}

/// Two setups on one WCS: it follows a block only when both read it.
#[test]
fn a_shared_wcs_follows_only_a_block_that_each_setup_reads() {
    let (w, mut h) = world();
    let wcs = setup::wcs_entity_name(&w, Some("A"));
    let anchor = wcs_stock_anchor::of_setup(&w, Some("A")).expect("anchored");
    assert!(wcs_stock_anchor::counts(&w, &wcs, &anchor, &Rehold::default()), "A alone reads its block");
    let e = model::find_by_name(&w, "B").expect("B");
    let mut def = setup::def_of(&w, "B").expect("a setup");
    def.wcs = wcs.clone();
    e.entity_view(&w).set(def);
    let before = origin(&w, "A");
    assert!(!wcs_stock_anchor::counts(&w, &wcs, &anchor, &Rehold::default()), "B reads another block");
    h.execute(&w, ActivateSetup::new(&w, Some("A")).expect("A"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 60.0, dz: 30.0 }, Location::default()).expect("grow"));
    assert!(near(origin(&w, "A"), before), "{:?}", origin(&w, "A"));
    assert!(!wcs_stock_anchor::counts(&w, "nobody/WCS", &anchor, &Rehold::default()), "no setup places it");
}

/// With no hold to write, `Rehold` reads what `setup_stock::effective`
/// reads: the first setup, the same hold, a turn, a pick and a link.
#[test]
fn no_planned_hold_reads_the_stock_source_as_it_stands() {
    let (w, mut h) = world();
    let same = |w: &World, want: Option<StockSource>| {
        assert_eq!(Rehold::default().source(w, "A"), None, "the first setup");
        assert_eq!(setup_stock::effective(w, "B"), want);
        assert_eq!(Rehold::default().source(w, "B"), want);
    };
    same(&w, Some(StockSource::Own));
    turn(&w, &mut h, "B", [90.0, 0.0, 0.0]);
    same(&w, Some(StockSource::FromPrevious));
    h.execute(&w, SetSetupStockSource::new(&w, "B", StockSource::Own).expect("own"));
    same(&w, Some(StockSource::Own));
    assert!(h.undo(&w) && h.undo(&w));
    h.execute(&w, SetSetupRelative::link(&w, "B", "A", [0.0; 3]).expect("link"));
    same(&w, Some(StockSource::FromPrevious));
}
