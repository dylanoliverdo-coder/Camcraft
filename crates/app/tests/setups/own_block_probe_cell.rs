//! #9266: the height that "Probe work offset" expects, after a cutter that is much
//! larger than the probe. The wall of the cut is beside the touch, nearer than a
//! cell of the cutter alone, so that cell stood at the height of the wall.
//! Gate map: covers app::operation::setup_probe_aim and app::rest::standing.
//! Provenance: our own blocks, our own numbers (the rows of the review of PR #9368).

use super::own_block_copy_off::{copied, probe_target_z};
use super::own_block_path::post;
use super::own_block_probed::{carried, hold, job};
use super::{CreateOperation, Height, History, OpParams, SrcRef, catalog_tool, model};
use camcraft_app::commands::{ActivateSetup, AddTool, EditOperationParams, RegenerateProgram, SetSetupProbeWorkOffset, SetSetupWorkOffset};
use camcraft_app::geo2d::Point2;
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use flecs_ecs::prelude::World;

const BLOCK: StockShape = StockShape::Box { dx: 200.0, dy: 200.0, dz: 20.0 };
const FLOOR: f64 = 19.6;

/// One pass of a cutter of 50 mm to Z19.6, with its wall at `wall` (X).
fn wide_slot(wall: f64) -> OpParams {
    let x = wall - 25.0;
    OpParams::Slot {
        links: Links::PLANAR, a: Point2::new(x, -60.0), b: Point2::new(x, 60.0), width: 50.0, stock_to_leave: 0.0,
        clearance_z: Height::fixed(31.0), retract_z: Some(Height::fixed(25.0)), top_z: Height::fixed(20.0), bottom_z: Height::fixed(FLOOR),
        stepdown: 4.0, stepover: 20.0, feed: 1200.0, plunge_feed: 300.0, climb: true, entry: Entry3D::Plunge, helix_radius: 1.0,
        blend_turns: false, blend_radius: None, tilt: None, extend_start: 0.0, extend_end: 0.0, floor_radius: 0.0, picks: Default::default(),
    }
}

/// Setup1 has the slot, and Setup2 only the probe, on its own stock or on what
/// Setup1 leaves.
fn probed_after(wall: f64, own_stock: bool) -> World {
    let second = if own_stock { hold(BLOCK, false, Vec::new()) } else { carried(Vec::new()) };
    let world = job(vec![hold(BLOCK, false, Vec::new()), second]);
    let mut h = History::default();
    let mill = Tool { diameter: 50.0, shank_d: 50.0, flute_len: 30.0, ..catalog_tool("EM-0400-2FL") };
    h.execute(&world, AddTool::new(&world, "WIDE", mill).expect("tool"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
    h.execute(&world, CreateOperation::new(&world, "Wide", "WIDE", SrcRef::Stock, wide_slot(wall)).expect("slot"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("work offset"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
    h.execute(&world, RegenerateProgram::new(&world));
    let e = model::find_by_name(&world, "Wide").expect("slot");
    assert!(model::toolpath_of(&world, &e).is_some_and(|t| !t.path.moves.is_empty()), "the slot has a path");
    world
}

/// The three rows of the review, and the fourth: its own stock with no folder.
#[test]
fn the_wall_of_a_large_cutter_beside_the_touch_is_not_its_height() {
    for own_stock in [false, true] {
        let z = probe_target_z(&probed_after(1.5, own_stock));
        assert!((z - FLOOR).abs() < 1e-4, "no folder, own stock {own_stock}: Z{z}");
        // Copy 1 is off and 20 mm away. Copy 2 cuts at the place of the row before.
        let world = probed_after(-18.5, own_stock);
        copied(&world, "Wide", [1.0, 0.0, 0.0], (2, 20.0), false);
        let z = probe_target_z(&world);
        assert!((z - FLOOR).abs() < 1e-4, "folder, own stock {own_stock}: Z{z}");
    }
}

/// With no folder ahead a carried probe has the reader of before #9266, so an old
/// cache with the same stamp has the same height. The two readers differ for a cut
/// that is suppressed: the old one still counts it, and the post holds the job.
#[test]
fn a_carried_probe_with_no_folder_keeps_its_reader() {
    let world = probed_after(1.5, false);
    let mut h = History::default();
    h.execute(&world, EditOperationParams::with_suppressed(&world, "Wide", true).expect("suppress"));
    let z = probe_target_z(&world);
    assert!((z - FLOOR).abs() < 1e-4, "Z{z}");
    assert!(post(&world).is_err(), "the cut is not in the program");
}

/// The other side: where the touch is on the wall, the block stands to its top.
#[test]
fn stock_that_stands_under_the_touch_keeps_its_height() {
    for own_stock in [false, true] {
        let z = probe_target_z(&probed_after(-1.5, own_stock));
        assert!((z - 20.0).abs() < 1e-4, "no folder, own stock {own_stock}: Z{z}");
        let world = probed_after(-21.5, own_stock);
        copied(&world, "Wide", [1.0, 0.0, 0.0], (2, 20.0), false);
        let z = probe_target_z(&world);
        assert!((z - 20.0).abs() < 1e-4, "folder, own stock {own_stock}: Z{z}");
    }
}
