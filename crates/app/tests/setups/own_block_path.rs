//! #9175: a setup with its own stock in the same hold. Beside that block the
//! stock of the setup before stands to its old height. A path there went by
//! rapid to Z17 and cut 44 mm deep, and the post said nothing.
//! Gate map: covers app::operation::standing_path and app::posting.
//! Provenance: our own blocks, our own numbers.

use super::{CreateOperation, CreateSetup, Height, HeightReference, History, OpParams, SrcRef, add_tool, at, new_world};
use camcraft_app::commands::{ActivateSetup, ImportModel, RegenerateProgram, SetSetupStockSource, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::Tilt;
use camcraft_app::posting::{self, builtin_post_text};
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::{Backend, FIELD_BAND, with_carry_engine};
use flecs_ecs::prelude::World;

pub(super) const TOOL: &str = "EM-0400-2FL";
pub(super) const OWN: StockShape = StockShape::Box { dx: 40.0, dy: 40.0, dz: 15.0 };

/// A Face with its clearance `over` the top of its stock.
pub(super) fn face(over: f64, cut_z: f64, top_z: Option<f64>) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None, stepover: 3.0,
        clearance_z: Height::of(HeightReference::TopOfStock, over), cut_z: Height::fixed(cut_z), top_z: top_z.map(Height::fixed),
        stepdown: top_z.map(|_| 1.0), feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
    }
}

/// Setup1 on a block of 60 x 60 with a Face to `stands`, and Setup2 in the
/// same hold with the stock `own` and `faces`.
fn document(own: StockShape, faces: &[(&str, OpParams)]) -> World {
    beside(58.0, own, faces)
}

fn beside(stands: f64, own: StockShape, faces: &[(&str, OpParams)]) -> World {
    let world = new_world();
    let mut h = History::default();
    // The part is under each cut; as the stock of Setup2 it is as high as `OWN`.
    let high = if matches!(own, StockShape::FromModel { .. }) { 15.0 } else { 14.0 };
    h.execute(&world, ImportModel::from_mesh("casting", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, high))));
    add_tool(&world, &mut h, TOOL);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: stands + 2.0 }, at(0.0, 0.0, 0.0)).expect("block"));
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face(25.0, stands, None)).expect("Face1"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if setup_stock::effective(&world, "Setup2") != Some(StockSource::Own) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("its own stock"));
    }
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
    h.execute(&world, SetStock::new(&world, own, at(0.0, 0.0, 0.0)).expect("own block"));
    for (name, params) in faces {
        h.execute(&world, CreateOperation::new(&world, name, TOOL, SrcRef::Stock, params.clone()).expect("face"));
    }
    h.execute(&world, RegenerateProgram::new(&world));
    world
}

pub(super) fn post(world: &World) -> Result<String, String> {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!("camcraft-9175-{}-{n}.nc", std::process::id()));
    let out = posting::post_script(world, &file, builtin_post_text("Fanuc").expect("fanuc")).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&file);
    out.map(|p| p.program)
}

/// The problems of the carried stock clause.
pub(super) fn held(world: &World) -> Vec<String> {
    let report = posting::verification_report(world);
    let kinds = report.kind_names();
    report.problems.iter().zip(kinds).filter(|(_, k)| *k == Some("carried_stock")).map(|(p, _)| p.clone()).collect()
}

#[track_caller]
pub(super) fn names_the_stock(world: &World, op: &str) {
    let held = held(world);
    assert_eq!(held.len(), 1, "{held:?}");
    assert!(held[0].contains(op) && held[0].contains("rapids at Z17") && held[0].contains("Z58"), "{}", held[0]);
}

/// The job of the issue.
#[test]
fn a_path_beside_the_own_block_holds_the_post_and_names_the_stock() {
    let world = document(OWN, &[("Face2", face(45.0, 14.0, None))]);
    let why = post(&world).expect_err("44 mm of stock stand in the way");
    assert!(why.contains("Face2") && why.contains("Z58"), "{why}");
    names_the_stock(&world, "Face2");
}

/// The clause reads the cached path, so a saved file needs no new generation.
#[test]
fn a_reopened_file_is_held_too() {
    let world = document(OWN, &[("Face2", face(45.0, 14.0, None))]);
    let saved = camcraft_app::project::save_text(&world).expect("save");
    let reopened = new_world();
    camcraft_app::project::open(&reopened, &saved).expect("open");
    names_the_stock(&reopened, "Face2");
}

/// The program sim refuses a clip to a block from a model. The stock beside it
/// is read without that clip.
#[test]
fn an_own_block_from_a_model_is_held_too() {
    let world = document(StockShape::FromModel { source: "casting".into() }, &[("Face2", face(45.0, 14.0, None))]);
    names_the_stock(&world, "Face2");
}

#[test]
fn a_round_own_block_is_held_too() {
    let world = document(StockShape::Cylinder { diameter: 40.0, height: 15.0 }, &[("Face2", face(45.0, 14.0, None))]);
    names_the_stock(&world, "Face2");
}

#[test]
fn the_field_engine_gives_the_same_answer() {
    let world = document(OWN, &[("Face2", face(45.0, 14.0, None))]);
    with_carry_engine(Backend::Field { band: FIELD_BAND }, || names_the_stock(&world, "Face2"));
}

/// A Face that states the top of the standing stock takes it down in steps.
/// Its own moves go back over its cuts, and the next path runs where they were.
#[test]
fn the_own_cuts_of_the_setup_count() {
    let down = ("Face2", face(45.0, 14.0, Some(20.0)));
    let world = beside(20.0, OWN, &[down.clone(), ("Face3", face(45.0, 14.0, None))]);
    assert!(held(&world).is_empty(), "{:?}", held(&world));
    post(&world).expect("the stock is gone before Face3");
    // The other way round, Face3 is the one in the stock.
    let held = held(&beside(20.0, OWN, &[("Face3", face(45.0, 14.0, None)), down]));
    assert!(held.len() == 1 && held[0].contains("Face3") && held[0].contains("rapids at Z17") && held[0].contains("Z20"), "{held:?}");
}

/// Each rapid is above the standing stock at Z16.5. The feeds cut 2.5 mm where
/// the operation reads 1 mm, until it states the top that stands there.
#[test]
fn a_feed_into_stock_above_the_stated_top_is_held() {
    let held_at = |top_z| held(&beside(16.5, OWN, &[("Face2", face(45.0, 14.0, top_z))]));
    let held = held_at(None);
    assert!(held.len() == 1 && held[0].contains("cuts at Z14") && held[0].contains("Z16.5") && held[0].contains("(Z15)"), "{held:?}");
    assert!(held_at(Some(16.5)).is_empty(), "{:?}", held_at(Some(16.5)));
}

/// The columns stand upright, so they cannot judge a tilted tool.
#[test]
fn a_tilted_path_below_the_standing_stock_is_held_by_name() {
    let mut params = face(45.0, 14.5, None);
    if let OpParams::Face { tilt, clearance_z, .. } = &mut params {
        *tilt = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 10.0, origin: [0.0, 0.0, 15.0] });
        *clearance_z = Height::fixed(75.0);
    }
    let held = held(&document(OWN, &[("Face2", params)]));
    assert!(held.len() == 1 && held[0].contains("Face2") && held[0].contains("tilted") && held[0].contains("Z58"), "{held:?}");
}

/// No stock stands outside a block that is as wide as the first.
#[test]
fn a_lower_block_as_wide_as_the_first_posts() {
    let world = document(StockShape::Box { dx: 60.0, dy: 60.0, dz: 15.0 }, &[("Face2", face(45.0, 14.0, None))]);
    assert!(held(&world).is_empty(), "{:?}", held(&world));
}
