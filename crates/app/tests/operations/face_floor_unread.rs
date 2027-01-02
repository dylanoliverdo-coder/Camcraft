//! #8903: a Face in a setup whose incoming stock cannot be read in full. After
//! a tilted cut the upright cuts give the bottom, and a stock with nothing left
//! in it is said on the path.
//!
//! Provenance: the issue's own set-up; expected heights are hand math. No
//! vendor material.
//!
//! Gate map (#8903): covers app::operation (face_job, stamp_8825),
//! app::rest (across, upright), app::posting.

use camcraft_app::commands::{
    ActivateSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupRelative, SetSetupStockSource,
    SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef, Tilt};
use camcraft_app::schema::Location;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

use super::face_floor::{UNDER, add_mill, cut, face, posts};

const TILTED: &str = "cannot be read after a tilted cut, so Cut Z was checked only against the stock without the tilted cuts";
const NOTHING: &str = "left no stock thicker than 0.020 mm for this Face";

fn make(world: &World, h: &mut History, name: &str, params: OpParams) {
    h.execute(world, CreateOperation::new(world, name, "T", SrcRef::Stock, params).expect(name));
    h.execute(world, GenerateOperation::new(world, name).expect(name));
}

/// A Face tilted 45 degrees over the plate: it cuts air and an edge.
fn tilted() -> OpParams {
    let mut p = face(4.0, Height::fixed(20.0), 60.0);
    if let OpParams::Face { tilt, .. } = &mut p {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin: [0.0; 3] });
    }
    p
}

/// The issue's plate, 60 x 60 x 6 mm from Z -2 to Z 4. Setup1 cuts the tilted
/// Face when `lean`, then an upright Face down to `top`. Setup2 is turned over
/// and takes what is left: its uncut bottom is Z -4, its real one is `-top`.
/// The part stands beside the plate, so the part check holds nothing. Its
/// centre is at Z 0, so the turn about it makes Z into -Z.
fn turned_plate(lean: bool, top: f64) -> (World, History) {
    let (world, mut h) = first_setup(lean, top);
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [180.0, 0.0, 0.0]).expect("turned over"));
    (world, h)
}

/// Setup1 of [`turned_plate`] alone.
fn first_setup(lean: bool, top: f64) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(100.0, -10.0, -0.5), Point3::new(120.0, 10.0, 0.5))));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 6.0 }, at).expect("stock"));
    add_mill(&world, &mut h);
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    if lean {
        make(&world, &mut h, "Tilted", tilted());
    }
    make(&world, &mut h, "Top", face(4.0, Height::fixed(top), 40.0));
    (world, h)
}

#[test]
fn after_a_tilted_cut_a_face_under_the_upright_cuts_is_refused() {
    for lean in [false, true] {
        for (z, legal) in [(-3.9, false), (-0.1, false), (-4.1, false), (0.0, true), (0.5, true)] {
            let tag = format!("lean {lean}, Cut Z {z}");
            let (world, mut h) = turned_plate(lean, 0.0);
            match cut(&world, &mut h, face(4.0, Height::fixed(z), 40.0)) {
                Ok(path) => {
                    assert!(legal, "{tag}: generates under the stock, posts: {}, {:?}", posts(&world, "8903-under"), path.notes);
                    assert_eq!(path.notes.iter().any(|n| n.contains(TILTED)), lean, "{tag}: {:?}", path.notes);
                }
                Err(why) => {
                    assert!(!legal && why.contains(UNDER), "{tag}: {why}");
                    assert!(why.contains(&format!("Cut Z {z:.3}")) && why.contains("stock bottom Z 0.000"), "{tag}: {why}");
                    assert!(!posts(&world, &format!("8903-{lean}-{z}")), "{tag}: nothing posts");
                }
            }
        }
    }
}

#[test]
fn a_face_on_a_stock_with_nothing_left_says_so() {
    // Setup1 faces down to Z -1.99 (a film of 0.01 mm) or to the bottom Z -2.
    for (lean, top, empty) in [(false, -1.99, true), (false, -2.0, true), (true, -2.0, true), (false, -1.9, false)] {
        let (world, mut h) = turned_plate(lean, top);
        let path = cut(&world, &mut h, face(4.0, Height::fixed(2.0), 40.0)).expect("at the top of the uncut block");
        assert_eq!(path.notes.iter().any(|n| n.contains(NOTHING)), empty, "lean {lean}, top {top}: {:?}", path.notes);
    }
}

#[test]
fn the_refusal_of_a_tilted_face_states_the_heights_as_the_field_does() {
    // 45 degrees about X from Z 5: the lowest corner of the block Y -25..25,
    // Z 0..20 is 30 / sqrt(2) = 21.213 under the origin, Z -16.213 as typed.
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 20.0 }, Location::default()).expect("stock"));
    add_mill(&world, &mut h);
    let mut p = face(4.0, Height::fixed(-16.263), 60.0);
    if let OpParams::Face { tilt, .. } = &mut p {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin: [0.0, 0.0, 5.0] });
    }
    let why = cut(&world, &mut h, p).expect_err("under the tilted stock");
    assert!(why.contains("Cut Z -16.263 is 0.050 mm below the stock bottom Z -16.213"), "{why}");
}

/// Setup `name` takes what is left of `from`; turned over about X when `turn`.
/// A tilted plane is not supported in a turned setup, so the tilted cut sits in
/// an unturned one.
fn carried(world: &World, h: &mut History, name: &str, from: &str, turn: bool) {
    h.execute(world, CreateSetup::new(world, Some(name), Some(from)).expect(name));
    h.execute(world, SetSetupStockSource::new(world, name, StockSource::FromPrevious).expect("carry"));
    h.execute(world, ActivateSetup::new(world, Some(name)).expect("activate"));
    if turn {
        h.execute(world, SetSetupRelative::link(world, name, from, [180.0, 0.0, 0.0]).expect("turned over"));
    }
}

/// The issue's plate again, in three setups. Setup1 faces it down to Z 0;
/// Setup2 (not turned, stock Z -2 to 0) cuts the tilted Face; Setup3 is turned
/// over and takes the rest: its stock is Z 0 to 2, the bottom Z 0.
fn three_setups() -> (World, History) {
    let (world, mut h) = first_setup(false, 0.0);
    carried(&world, &mut h, "Setup2", "Setup1", false);
    make(&world, &mut h, "Tilted", tilted());
    carried(&world, &mut h, "Setup3", "Setup2", true);
    (world, h)
}

#[test]
fn a_face_two_setups_after_the_tilted_cut_is_held_to_the_upright_bottom() {
    for (z, legal) in [(-3.9, false), (-0.1, false), (0.0, true), (0.5, true)] {
        let (world, mut h) = three_setups();
        match cut(&world, &mut h, face(4.0, Height::fixed(z), 40.0)) {
            Ok(path) => {
                assert!(legal, "Cut Z {z}: generates under the stock, posts: {}", posts(&world, "9022-under"));
                assert!(path.notes.iter().any(|n| n.contains(TILTED)), "Cut Z {z}: {:?}", path.notes);
            }
            Err(why) => {
                assert!(!legal && why.contains(UNDER), "Cut Z {z}: {why}");
                assert!(why.contains(&format!("Cut Z {z:.3}")) && why.contains("stock bottom Z 0.000"), "Cut Z {z}: {why}");
                assert!(!posts(&world, &format!("9022-{z}")), "Cut Z {z}: nothing posts");
            }
        }
    }
}

#[test]
fn a_tilted_face_off_z_0_after_a_tilted_cut_states_the_heights_as_the_field_does() {
    // Setup2 holds the stock Z -2 to 0, Y -30..30. Tilted 45 degrees about X
    // from Z 5, its lowest corner (Y -30, Z -2) is (-2 - 5 - 30) / sqrt(2) =
    // -26.163 under the origin, Z -21.163 as typed. The tilted cut was in
    // Setup1, so the upright stock is what the check reads.
    let tilted_at = |z: f64| {
        let mut p = face(4.0, Height::fixed(z), 60.0);
        if let OpParams::Face { tilt, .. } = &mut p {
            *tilt = Some(Tilt { basis_version: 1, a_deg: 45.0, b_deg: 0.0, origin: [0.0, 0.0, 5.0] });
        }
        p
    };
    let plate = || {
        let (world, mut h) = first_setup(true, 0.0);
        carried(&world, &mut h, "Setup2", "Setup1", false);
        (world, h)
    };
    let (world, mut h) = plate();
    let why = cut(&world, &mut h, tilted_at(-21.213)).expect_err("under the tilted stock");
    assert!(why.contains("Cut Z -21.213 is 0.050 mm below the stock bottom Z -21.163"), "{why}");
    let (world, mut h) = plate();
    let path = cut(&world, &mut h, tilted_at(-21.1)).expect("on the tilted stock");
    assert!(path.notes.iter().any(|n| n.contains(TILTED)), "{:?}", path.notes);
}
