//! #8078: a setup that starts from its own stock, where that stock is still
//! the copy that `CreateSetup` made. When the stock of the source setup
//! grows later, the copy is too small: the rapids of the setup are judged
//! against less material than the machine holds. The post is held, naming
//! both setups and the missing length. #8830: the copy can stand in a setup
//! with no operation, under a setup that takes what it leaves; and the touch
//! of "Probe work offset" does not expect a copy above its source stock.
//! Provenance: our own fixtures over plain re-clamp practice; no vendor
//! material consulted.
//!
//! Gate map (#8078): covers app::setup_stock_copy, app::posting
//! (verification_report), app::commands (CreateSetup, SetStock), app::schema (CopiedStock).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    ActivateSetup, AddTool, AlignPartToSetup, CreateOperation, CreateSetup, History, ImportModel, RegenerateProgram,
    SetSetupProbeWorkOffset, SetSetupStockSource, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

#[path = "setup_stock_copy/chain.rs"]
mod chain;
#[path = "setup_stock_copy/excuse.rs"]
mod excuse;
#[path = "setup_stock_copy/no_cut_between.rs"]
mod no_cut_between;
#[path = "setup_stock_copy/probe.rs"]
mod probe;
#[path = "setup_stock_copy/left_out.rs"]
mod left_out;
#[path = "setup_stock_copy/open_own_stock.rs"]
mod open_own_stock;
#[path = "setup_stock_copy/stated_between.rs"]
mod stated_between;

const TOOL: &str = "EM-0400-2FL";

fn face(cut_z: f64) -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(24.0),
        cut_z: Height::fixed(cut_z),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn set_stock(world: &World, h: &mut History, setup: &str, shape: StockShape, z: f64) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    let at = Location { pos: Point3::new(0.0, 0.0, z), ..Default::default() };
    h.execute(world, SetStock::new(world, shape, at).expect("stock"));
}

fn block(dz: f64) -> StockShape {
    StockShape::Box { dx: 64.0, dy: 44.0, dz }
}

fn add_face(world: &World, h: &mut History, setup: &str, name: &str) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    let op = CreateOperation::new(world, name, TOOL, SrcRef::Stock, face(20.0)).expect("create");
    h.execute(world, op);
}

/// The 60 x 40 x 20 block of the issue in `stock` from Z -2, faced in
/// Setup1, and Setup2 made from Setup1 (a copy of its stock).
fn document(stock: StockShape) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-30.0, -20.0, 0.0), Point3::new(30.0, 20.0, 20.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, stock, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    add_face(&world, &mut h, "Setup1", "Face1");
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    (world, h)
}

/// [`document`] turned over in Setup2, which takes its own stock.
fn turned_over() -> (World, History) {
    let (world, mut h) = document(block(24.0));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own"));
    add_face(&world, &mut h, "Setup2", "Face2");
    h.execute(&world, RegenerateProgram::new(&world));
    (world, h)
}

/// The problems of the clause of this file.
fn held(world: &World) -> Vec<String> {
    let report = posting::verification_report(world);
    let kinds = report.kind_names();
    report.problems.iter().zip(kinds).filter(|(_, k)| *k == Some("copied_stock")).map(|(p, _)| p.clone()).collect()
}

#[test]
fn a_copy_that_the_source_stock_outgrew_holds_the_post() {
    let (world, mut h) = turned_over();
    assert!(posting::post_setup_unwritten(&world).is_ok(), "an exact copy posts: {:?}", posting::post_setup_unwritten(&world).err());

    // The real blank is 12 mm thicker, under the part: Setup1 Z -14..22.
    set_stock(&world, &mut h, "Setup1", block(36.0), -14.0);
    h.execute(&world, RegenerateProgram::new(&world));
    let why = posting::post_setup_unwritten(&world).expect_err("12 mm stand in the way of Setup2's rapids: the post is held");
    assert!(why.contains("Setup1") && why.contains("Setup2") && why.contains("12 mm in +Z"), "{why}");
    assert_eq!(held(&world).len(), 1, "{:?}", held(&world));

    // The hold stays in a saved and reopened project.
    let saved = camcraft_app::project::save_text(&world).expect("save");
    let reopened = new_world();
    camcraft_app::project::open(&reopened, &saved).expect("open");
    assert_eq!(held(&reopened), held(&world));

    // Way out 1: the user states the stock of Setup2; undo holds again.
    set_stock(&world, &mut h, "Setup2", block(36.0), -2.0);
    assert!(held(&world).is_empty(), "{:?}", held(&world));
    h.undo(&world);
    assert_eq!(held(&world).len(), 1, "undo brings the copy back");

    // Way out 2: Setup2 takes what Setup1 leaves.
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    assert!(held(&world).is_empty(), "{:?}", held(&world));
}

#[test]
fn a_stated_smaller_stock_is_the_users_word() {
    let (world, mut h) = turned_over();
    // Setup2 holds a different, smaller piece: stated, not copied.
    set_stock(&world, &mut h, "Setup2", block(23.0), -1.0);
    set_stock(&world, &mut h, "Setup1", block(36.0), -14.0);
    assert!(held(&world).is_empty(), "{:?}", held(&world));
}

#[test]
fn a_source_stock_that_shrinks_holds_nothing() {
    let (world, mut h) = turned_over();
    set_stock(&world, &mut h, "Setup1", block(22.0), 0.0);
    assert!(held(&world).is_empty(), "{:?}", held(&world));
}

#[test]
fn the_same_hold_is_judged_and_a_setup_without_an_operation_is_not() {
    // Setup2 holds the part as Setup1 does: its own stock, never picked.
    let (world, mut h) = document(block(24.0));
    set_stock(&world, &mut h, "Setup1", block(29.0), -2.0);
    assert!(held(&world).is_empty(), "no operation of Setup2 is in the program: {:?}", held(&world));
    add_face(&world, &mut h, "Setup2", "Face2");
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::Own));
    let why = held(&world);
    assert!(why.len() == 1 && why[0].contains("5 mm in +Z"), "{why:?}");
}

/// Setup3 made from Setup2, made from Setup1. Setup3 is turned over on its
/// own stock and has an operation; Setup2 has none.
fn copy_of_a_copy() -> (World, History) {
    let (world, mut h) = document(block(24.0));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup3", AlignPreset::FlipX).expect("flip"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::Own).expect("own"));
    add_face(&world, &mut h, "Setup3", "Face3");
    assert!(held(&world).is_empty(), "an exact copy of a copy: {:?}", held(&world));
    (world, h)
}

#[test]
fn a_copy_of_a_copy_is_compared_with_the_first_stock() {
    let (world, mut h) = copy_of_a_copy();
    set_stock(&world, &mut h, "Setup1", block(36.0), -14.0);
    let why = held(&world);
    assert!(why.len() == 1 && why[0].contains("Setup1") && why[0].contains("Setup3") && why[0].contains("12 mm in +Z"), "{why:?}");
    h.execute(&world, RegenerateProgram::new(&world));
    let refused = posting::post_setup_unwritten(&world).expect_err("Setup2 has no operation, and Setup3 holds the grown blank");
    assert!(refused.contains("a copy of the stock of setup 'Setup1'"), "{refused}");

    // A setup between that takes what Setup1 leaves stands on that stock too.
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
    assert_eq!(held(&world), why);
}

#[test]
fn a_stated_stock_between_ends_the_chain() {
    let (world, mut h) = copy_of_a_copy();
    set_stock(&world, &mut h, "Setup1", block(36.0), -14.0);
    // Setup2 holds a different piece, and Setup3 is a copy of that one.
    set_stock(&world, &mut h, "Setup2", block(24.0), -2.0);
    assert!(held(&world).is_empty(), "{:?}", held(&world));
    set_stock(&world, &mut h, "Setup2", block(29.0), -7.0);
    let why = held(&world);
    assert!(why.len() == 1 && why[0].contains("Setup2") && why[0].contains("5 mm in +Z"), "{why:?}");
}

#[test]
fn a_block_round_a_copied_bar_is_found_at_its_corners() {
    let bar = StockShape::Cylinder { diameter: 80.0, height: 24.0 };
    let (world, mut h) = document(bar);
    add_face(&world, &mut h, "Setup2", "Face2");
    assert!(held(&world).is_empty(), "an exact copy of a bar: {:?}", held(&world));
    // The same bounds, but the corners stand 40 * (sqrt 2 - 1) mm outside.
    set_stock(&world, &mut h, "Setup1", StockShape::Box { dx: 80.0, dy: 80.0, dz: 24.0 }, -2.0);
    let why = held(&world);
    assert!(why.len() == 1 && why[0].contains("16.569 mm out from its round side"), "{why:?}");
}

/// Undo must retain the undeclared copy marker. Turning a copy into an
/// explicit blank would silently lift the post hold after the source grows.
#[test]
fn undoing_delete_of_the_copy_or_its_setup_preserves_the_post_hold() {
    use camcraft_app::commands::{DeleteEntity, DeleteSetup};
    use camcraft_app::setup;

    for remove_setup in [false, true] {
        let (world, mut h) = document(block(24.0));
        let target = Some("Setup2");
        assert!(!setup_stock::has_declared_stock(&world, target));
        if remove_setup {
            h.execute(&world, DeleteSetup::new(&world, "Setup2").expect("unused setup"));
        } else {
            let stock = setup::stock_entity_name(&world, target);
            h.execute(&world, DeleteEntity::new(&world, &stock).expect("copied stock"));
        }
        assert!(h.undo(&world));
        assert!(setup::exists(&world, "Setup2") && setup::stock_entity(&world, target).is_some());
        assert!(!setup_stock::has_declared_stock(&world, target));

        // Match turned_over(): turning the part offers a carried stock.
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("own"));
        add_face(&world, &mut h, "Setup2", "Face2");
        set_stock(&world, &mut h, "Setup1", block(36.0), -14.0);
        h.execute(&world, RegenerateProgram::new(&world));
        assert_eq!(held(&world).len(), 1, "post still checks the restored copy");
    }
}

fn square(dz: f64) -> StockShape {
    StockShape::Box { dx: 60.0, dy: 60.0, dz }
}

fn face_from(world: &World, h: &mut History, setup: &str, name: &str, cut: f64, clearance: f64) {
    h.execute(world, ActivateSetup::new(world, Some(setup)).expect("activate"));
    let mut params = face(cut);
    if let OpParams::Face { clearance_z, .. } = &mut params {
        *clearance_z = Height::fixed(clearance);
    }
    h.execute(world, CreateOperation::new(world, name, TOOL, SrcRef::Stock, params).expect("create"));
}

/// #8830: a block of 60 x 60 x 20 in Setup1, Setup2 made from it (an unedited
/// copy, no operation), and Setup3 made from Setup2, which takes what Setup2
/// leaves: a probed work offset and a Face to Z19 from `clearance`.
/// `first` is the Z of a Face in Setup1, if it has one.
fn standing(first: Option<f64>, clearance: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    h.execute(&world, SetStock::new(&world, square(20.0), Location::default()).expect("stock"));
    for name in [TOOL, "PRB-0400"] {
        let tool = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("add tool"));
    }
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    if let Some(z) = first {
        face_from(&world, &mut h, "Setup1", "Face1", z, clearance);
    }
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::FromPrevious).expect("carry"));
    face_from(&world, &mut h, "Setup3", "Face3", 19.0, clearance);
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("probe"));
    h.execute(&world, RegenerateProgram::new(&world));
    (world, h)
}

/// The stock of Setup1 is `dz` high now, and each path is generated again.
fn first_stock(world: &World, h: &mut History, dz: f64) {
    set_stock(world, h, "Setup1", square(dz), 0.0);
    h.execute(world, RegenerateProgram::new(world));
}

#[test]
fn an_old_copy_in_a_setup_without_an_operation_holds_the_setup_that_stands_on_it() {
    for clearance in [30.0, 65.0] {
        let (world, mut h) = standing(None, clearance);
        let posted = posting::post_setup_unwritten(&world);
        assert!(posted.is_ok(), "an equal copy posts: {:?}", posted.err());

        first_stock(&world, &mut h, 40.0);
        let why = posting::post_setup_unwritten(&world).expect_err("20 mm of Setup1 stand over the copy");
        assert!(why.contains("setup 'Setup2' starts from its own stock, a copy of the stock of setup 'Setup1'"), "{why}");
        assert!(why.contains("20 mm in +Z") && why.contains("a rapid in 'Setup3'"), "{why}");
        assert_eq!(held(&world).len(), 1, "one line for the one old copy: {:?}", held(&world));

        // The way out that the text names: the carry then starts in Setup1.
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
        assert!(held(&world).is_empty(), "{:?}", held(&world));
    }
}

#[test]
fn a_cut_in_a_setup_before_brings_the_real_block_past_the_old_copy() {
    for clearance in [30.0, 65.0] {
        // Face1 is right for the block of 40. Face3 goes to Z19 in one step.
        let (world, mut h) = standing(None, clearance);
        set_stock(&world, &mut h, "Setup1", square(40.0), 0.0);
        face_from(&world, &mut h, "Setup1", "Face1", 39.5, 80.0);
        h.execute(&world, RegenerateProgram::new(&world));
        assert!(held(&world).is_empty(), "the copy is not in the way of the real block: {:?}", held(&world));
        let why = posting::post_setup_unwritten(&world).expect_err("Face3 is in the block of 40");
        assert!(why.contains("Face3") && !why.contains("Face1"), "the checks judge Face3 on the real block: {why}");

        let (world, mut h) = standing(None, clearance);
        face_from(&world, &mut h, "Setup2", "Face2", 19.5, clearance);
        first_stock(&world, &mut h, 40.0);
        assert!(posting::post_setup_unwritten(&world).is_err(), "a Face in Setup2");
        let why = held(&world);
        assert!(why.len() == 1 && why[0].contains("a rapid in 'Setup2'"), "Setup2 is judged for itself: {why:?}");
    }
}

#[test]
fn a_probe_that_expects_the_copy_above_a_lower_source_stock_holds_the_post() {
    let (world, mut h) = standing(None, 30.0);
    first_stock(&world, &mut h, 10.0);
    let why = posting::post_setup_unwritten(&world).expect_err("the touch at Z20 is 10 mm over the stock");
    assert!(why.contains("ProbeWCS1") && why.contains("Setup1") && why.contains("Setup2"), "{why}");
    assert!(why.contains("10 mm lower"), "{why}");

    // Without the probe the larger copy is the safe side, as before.
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), false).expect("probe off"));
    assert!(held(&world).is_empty(), "{:?}", held(&world));
}

#[test]
fn a_probe_that_aims_at_what_an_earlier_cut_leaves_is_not_held() {
    // The Face in Setup1 starts the program on the real block, so the touch
    // of Setup3 expects that block, not the larger copy in Setup2.
    let (world, mut h) = standing(Some(9.5), 30.0);
    first_stock(&world, &mut h, 10.0);
    let probe = camcraft_app::model::find_by_name(&world, "ProbeWCS1").expect("probe");
    let path = camcraft_app::model::toolpath_of(&world, &probe).expect("the probe has a path").path;
    let touch = path.moves[path.probes[0].index].to.z;
    assert!((touch - 9.5).abs() < 1e-6, "the touch expects Z{touch}");
    assert!(held(&world).is_empty(), "{:?}", held(&world));
}
