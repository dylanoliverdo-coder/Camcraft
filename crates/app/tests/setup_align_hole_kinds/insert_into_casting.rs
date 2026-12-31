//! #10163: a jaw that is put into a casting from the fixture library, or as a profile
//! fixture, asks each operation that cuts the casting, as the first import of the same jaw
//! does (#10018). The old program posted, with the tool through the jaw.
//! Provenance: the steps of the issue, over the job of `turn_fixture_casting`.
use super::import_into_casting::{source, typed_heights};
use super::turn_casting::reviewed;
use super::turn_fixture_casting::{casting, program};
use super::version_into_casting::{at, insert_vise_in, wrong_after};
use super::version_places::own_notes;
use super::version_places_stock::block;
use super::*;
use camcraft_app::accessory::Accessory;
use camcraft_app::commands::turn_places::LOOSE;
use camcraft_app::commands::{AccessoryPlacement, ImportFixture, InsertAccessory, InsertFixture, InsertPlate, InsertProfileFixture, InsertVise, PlaceModVisePair, PlatePlacement, VisePlacement};
use camcraft_app::fixture_library::FixtureEntry;
use camcraft_app::fixture_profile::{ExtrudeAxis, FixtureProfile, ProfilePoint};
use camcraft_app::plate;
use camcraft_app::vise;

const JAW: &str = "Jaw";

/// The slot is from X-34 to X-26 in a casting whose side is at X-50.
const IN_THE_SLOT: f64 = -30.0;
const BESIDE: f64 = -80.0;

#[derive(Clone, Copy, Debug)]
enum How {
    Import,
    Library,
    LibraryProfile,
    Profile,
}

fn square() -> FixtureProfile {
    let points = [(-4.0, -4.0), (4.0, -4.0), (4.0, 4.0), (-4.0, 4.0)].map(|(u, v)| ProfilePoint::line(u, v));
    FixtureProfile::Extruded { points: points.to_vec(), axis: ExtrudeAxis::Z, depth: 14.0 }
}

/// The jaw of `setup`, 8 x 8 x 14 mm, in one step.
fn put(world: &World, h: &mut History, how: How, setup: &str, x: f64) {
    let entry = |profile| FixtureEntry { name: JAW.into(), note: None, datum: Location::default(), facets: block(8.0, 8.0, 14.0), step_source: None, profile };
    let to = Location { pos: Point3::new(x, 0.0, 0.0), ..Default::default() };
    let library = |entry: &FixtureEntry| InsertFixture::new(world, entry, Some(setup), to).expect("from the library");
    match how {
        How::Import => {
            let import = ImportModel::from_mesh(JAW, Mesh::from_facets(at(x, 0.0, block(8.0, 8.0, 14.0))));
            h.execute(world, ImportFixture::new(world, import, Some(setup)).expect("the import"));
        }
        How::Library => h.execute(world, library(&entry(None))),
        How::LibraryProfile => h.execute(world, library(&entry(Some(square())))),
        How::Profile => h.execute(world, InsertProfileFixture::new(world, JAW, square(), Some(setup), to).expect("the profile")),
    }
}

/// The job of the issue, for each way that a jaw comes in. An undo takes the jaw and the
/// note away, and the program is the first one again (`wrong_after`).
#[test]
fn a_jaw_that_is_inserted_into_the_casting_asks_as_its_import_does() {
    let mut bad = Vec::new();
    for kind in [OpType::Slot, OpType::Face, OpType::Pocket, OpType::Contour] {
        for how in [How::Import, How::Library, How::LibraryProfile, How::Profile] {
            for (setup, x) in [("Setup2", IN_THE_SLOT), ("Setup2", BESIDE), ("Setup1", IN_THE_SLOT)] {
                let (world, mut h) = casting();
                typed_heights(&world, kind);
                reviewed(&world, &mut h);
                program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}: posts before: {why}"));
                if let Some(why) = wrong_after(&world, &mut h, |w, h| put(w, h, how, setup, x), x == IN_THE_SLOT, &[LOOSE]) {
                    bad.push(format!("{kind:?}, {how:?} for {setup} at X{x}: {why}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The places of the operation are on the part, and it cuts the casting (#10060). A jaw of
/// the setup that cuts asks nothing here: its strike check reads the jaw.
#[test]
fn an_operation_on_the_part_asks_at_an_insert_of_a_jaw_of_the_next_setup() {
    let mut bad = Vec::new();
    for kind in [OpType::Slot, OpType::Face, OpType::Pocket] {
        for how in [How::Import, How::Library, How::LibraryProfile, How::Profile] {
            for x in [IN_THE_SLOT, BESIDE - 5.0] {
                let (world, mut h) = casting();
                typed_heights(&world, kind);
                source(&world, "part");
                reviewed(&world, &mut h);
                program(&world, &mut h).unwrap_or_else(|why| panic!("{kind:?}: posts before: {why}"));
                if let Some(why) = wrong_after(&world, &mut h, |w, h| put(w, h, how, "Setup2", x), x == IN_THE_SLOT, &[LOOSE]) {
                    bad.push(format!("{kind:?}, {how:?} at X{x}: {why}"));
                }
            }
            let (world, mut h) = casting();
            typed_heights(&world, kind);
            source(&world, "part");
            reviewed(&world, &mut h);
            put(&world, &mut h, how, "Setup1", IN_THE_SLOT);
            let end = program(&world, &mut h);
            if !own_notes(&world, "Slot").is_empty() || end.is_ok() {
                bad.push(format!("{kind:?}, {how:?} for Setup1: {end:?}"));
            }
        }
    }
    assert!(bad.is_empty(), "{} rows:\n{}", bad.len(), bad.join("\n"));
}

/// The redo brings the jaw and the note back, and the post is held again.
#[test]
fn a_redo_of_the_insert_asks_again() {
    for how in [How::Library, How::LibraryProfile, How::Profile] {
        let (world, mut h) = casting();
        reviewed(&world, &mut h);
        put(&world, &mut h, how, "Setup2", IN_THE_SLOT);
        assert_eq!(own_notes(&world, "Slot"), [LOOSE], "{how:?}");
        assert!(h.undo(&world) && own_notes(&world, "Slot").is_empty() && model::find_by_name(&world, JAW).is_none(), "{how:?}: undo");
        assert!(h.redo(&world) && own_notes(&world, "Slot") == [LOOSE] && model::find_by_name(&world, JAW).is_some(), "{how:?}: redo");
        assert!(program(&world, &mut h).is_err_and(|why| why.contains("Slot") && why.contains(LOOSE)), "{how:?}: held");
    }
}

/// A block of CamCraft stands in the slot: it asks as each other steel does. A vise or a
/// plate of CamCraft is the part of no stock: its move asks nothing, and so does its insert.
#[test]
fn each_other_insert_asks_what_its_move_asks() {
    let to = |x| Location { pos: Point3::new(x, 0.0, -7.0), ..Default::default() };
    let block = Accessory::Block { length: 8.0, width: 8.0, height: 14.0 };
    // A chuck asks with the shells of its own reading, not with the drawn facets.
    let chuck = Accessory::default_of("three_jaw_chuck").expect("a chuck");
    for (steel, x, asks) in [(&block, IN_THE_SLOT, true), (&block, BESIDE, false), (&chuck, 0.0, true), (&chuck, 400.0, false)] {
        let (world, mut h) = casting();
        reviewed(&world, &mut h);
        h.execute(&world, InsertAccessory::new(&world, steel, Some("Setup2"), AccessoryPlacement::At(to(x))).expect("the accessory"));
        assert_eq!(!own_notes(&world, "Slot").is_empty(), asks, "{steel:?} at X{x}");
    }
    let (world, mut h) = casting();
    reviewed(&world, &mut h);
    insert_vise_in(&world, &mut h, "Setup2", Point3::new(0.0, 0.0, 0.0));
    let table = plate::preset("300 x 300 mm").map(plate::PlatePreset::params).expect("preset");
    h.execute(&world, InsertPlate::new(&world, &table, Some("Setup2"), PlatePlacement::At(Location::default())).expect("the plate"));
    assert!(own_notes(&world, "Slot").is_empty(), "a vise and a plate: {:?}", own_notes(&world, "Slot"));
}

/// The usual ways to hold a stock leave a right job alone: a vise on the stock with
/// parallels under it, a pair of jaw blocks on a plate, and a chuck on a round stock.
#[test]
fn an_insert_that_holds_the_stock_asks_nothing() {
    let (world, mut h) = casting();
    reviewed(&world, &mut h);
    let vise = InsertVise::new(&world, &vise::size("6 in").expect("size").half_open(), Some("Setup1"), VisePlacement::FitStock).expect("the vise");
    let name = vise.name().to_owned();
    h.execute(&world, vise);
    let parallels = Accessory::Parallels { height: 10.0, thickness: 5.0, length: 60.0, spacing: 20.0 };
    let under = AccessoryPlacement::UnderStockInVise { vise: name, above: 5.0 };
    h.execute(&world, InsertAccessory::new(&world, &parallels, Some("Setup1"), under).expect("the parallels"));
    assert!(own_notes(&world, "Slot").is_empty(), "in the vise: {:?}", own_notes(&world, "Slot"));

    let (world, mut h) = casting();
    reviewed(&world, &mut h);
    let row = camcraft_app::modvise::preset("1 in grid 3/8-16").expect("preset");
    let (fixed, adjustable) = (row.fixed(), row.adjustable());
    let table = plate::preset("770MX table 28 x 15 in").map(plate::PlatePreset::params).expect("preset");
    let (x, y) = table.grid().locate("C14").expect("hole");
    let to = Location { pos: Point3::new(-fixed.centre_x() - x, -30.0 - fixed.face_offset - y, -10.0), ..Default::default() };
    let table = InsertPlate::new(&world, &table, Some("Setup1"), PlatePlacement::At(to)).expect("the plate");
    let name = table.name().to_owned();
    h.execute(&world, table);
    h.execute(&world, PlaceModVisePair::new(&world, &name, &fixed, &adjustable, "C14", 0.0).expect("the pair"));
    assert!(own_notes(&world, "Slot").is_empty(), "between the jaw blocks: {:?}", own_notes(&world, "Slot"));

    let mut bad = Vec::new();
    for kind in ["collet_chuck", "three_jaw_chuck", "four_jaw_chuck"] {
        for (diameter, turn) in [(40.0, 0.0), (84.0, 3.0), (120.0, 5.625)] {
            let (world, mut h) = casting();
            let bar = Location { rot: setup_align::rotation_from_angles([0.0, 0.0, turn]).expect("turn"), ..Default::default() };
            h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter, height: 60.0 }, bar).expect("a round stock"));
            reviewed(&world, &mut h);
            let mut chuck = Accessory::default_of(kind).expect("kind");
            match &mut chuck {
                Accessory::ThreeJawChuck(c) | Accessory::FourJawChuck(c) => c.body_diameter = 400.0,
                Accessory::ColletChuck(c) => (c.nose_diameter, c.body_diameter) = (300.0, 320.0),
                _ => panic!("no chuck"),
            }
            h.execute(&world, InsertAccessory::new(&world, &chuck, Some("Setup1"), AccessoryPlacement::OnStock).expect("the chuck"));
            if !own_notes(&world, "Slot").is_empty() {
                bad.push(format!("{kind} on {diameter} mm, turned {turn}"));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
