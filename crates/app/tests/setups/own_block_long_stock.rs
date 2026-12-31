//! #9432: the height that "Probe work offset" expects on a stock that is so long
//! that its grid has a larger cell than the probe needs. A wall beside the touch
//! is not the height of the touch.
//! Gate map: covers app::operation::setup_probe_aim, app::operation::stamp_8755,
//! app::stock_sim_held and sim::stock_sim::touch_top.
//! Provenance: our own blocks, our own numbers (the table of the issue).

use super::own_block_copy_off::{copied, probe_target_z};
use super::own_block_path::post;
use super::own_block_probed::{carried, hold, job};
use super::{CreateOperation, CreateSetup, Height, History, OpParams, SrcRef, at, catalog_tool, model};
use camcraft_app::commands::{
    ActivateSetup, AddTool, GenerateOperation, ImportModel, RegenerateProgram, SetSetupProbeWorkOffset, SetSetupStockSource,
    SetSetupWorkOffset, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use flecs_ecs::prelude::World;

const FLOOR: f64 = 19.6;

/// The stock of Setup1: a box, a model of the same size, or that model with a gap of
/// 0.0005 mm, as a file with rounded numbers has it. The post takes a gap of that size
/// for no gap, but the grid of such a stock keeps no cuts.
#[derive(Clone, Copy, Debug, PartialEq)]
enum First {
    Block,
    Bar,
    RoundedBar,
}

/// Length and width of the stock, and the diameter of the cutter.
#[derive(Clone, Copy, Debug)]
struct Size {
    dx: f64,
    dy: f64,
    cutter: f64,
}

fn long(dx: f64) -> Size {
    Size { dx, dy: 200.0, cutter: 50.0 }
}

fn block(size: Size) -> StockShape {
    StockShape::Box { dx: size.dx, dy: size.dy, dz: 20.0 }
}

fn bar(size: Size, gap: bool) -> Mesh {
    let (x, y) = (size.dx * 0.5, size.dy * 0.5);
    let whole = cube(Point3::new(-x, -y, 0.0), Point3::new(x, y, 20.0));
    let mut facets: Vec<Triangle> = whole.facets.iter().copied().collect();
    if gap {
        let bottom = facets.iter_mut().find(|f| [f.a, f.b, f.c].iter().all(|p| p.z == 0.0)).expect("a facet of the bottom");
        bottom.a.x += 0.0005;
    }
    Mesh { facets: facets.into(), solids: Default::default() }
}

/// One pass along X to Z19.6. Its wall is at `wall` (Y), and the floor is on the
/// side of the touch at Y0, or on the other side of the wall.
fn long_slot(wall: f64, cutter: f64) -> OpParams {
    let y = wall - cutter * 0.5;
    OpParams::Slot {
        links: Links::PLANAR, a: Point2::new(-60.0, y), b: Point2::new(60.0, y), width: cutter, stock_to_leave: 0.0,
        clearance_z: Height::fixed(31.0), retract_z: Some(Height::fixed(25.0)), top_z: Height::fixed(20.0), bottom_z: Height::fixed(FLOOR),
        stepdown: 4.0, stepover: cutter * 0.4, feed: 1200.0, plunge_feed: 300.0, climb: true, entry: Entry3D::Plunge, helix_radius: 1.0,
        blend_turns: false, blend_radius: None, tilt: None, extend_start: 0.0, extend_end: 0.0, floor_radius: 0.0, picks: Default::default(),
    }
}

/// Setup1 has the slot, and Setup2 only the probe, on its own stock or on what
/// Setup1 leaves.
fn probed_on(size: Size, wall: f64, own_stock: bool, first: First) -> World {
    let second = if own_stock { hold(block(size), false, Vec::new()) } else { carried(Vec::new()) };
    let world = job(vec![hold(block(size), false, Vec::new()), second]);
    let mut h = History::default();
    let mill = Tool { diameter: size.cutter, shank_d: size.cutter, flute_len: 30.0, ..catalog_tool("EM-0400-2FL") };
    h.execute(&world, AddTool::new(&world, "WIDE", mill).expect("tool"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
    if first != First::Block {
        h.execute(&world, ImportModel::from_mesh("bar", bar(size, first == First::RoundedBar)));
        h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "bar".into() }, at(0.0, 0.0, 0.0)).expect("bar"));
    }
    h.execute(&world, CreateOperation::new(&world, "Wide", "WIDE", SrcRef::Stock, long_slot(wall, size.cutter)).expect("slot"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("Setup2"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(3)).expect("work offset"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), true).expect("probe"));
    h.execute(&world, RegenerateProgram::new(&world));
    let e = model::find_by_name(&world, "Wide").expect("slot");
    assert!(model::toolpath_of(&world, &e).is_some_and(|t| !t.path.moves.is_empty()), "the slot has a path");
    world
}

fn probed_after(length: f64, wall: f64, own_stock: bool, first: First) -> World {
    probed_on(long(length), wall, own_stock, first)
}

/// The rows of the issue, and the wall on the other side of the touch: there the
/// block stands under the probe to its top.
const ROWS: [(f64, f64, f64); 6] =
    [(2000.0, 0.6, FLOOR), (2000.0, 0.8, FLOOR), (200.0, 0.6, FLOOR), (2000.0, -0.6, 20.0), (2000.0, -0.8, 20.0), (200.0, -0.6, 20.0)];

#[test]
fn a_wall_beside_the_touch_on_a_long_stock_is_not_its_height() {
    for own_stock in [false, true] {
        for (length, wall, want) in ROWS {
            let z = probe_target_z(&probed_after(length, wall, own_stock, First::Block));
            assert!((z - want).abs() < 1e-4, "{length} mm, wall Y{wall}, own stock {own_stock}: Z{z}");
        }
    }
}

/// Copy 1 is off and 60 mm away. Copy 2 cuts at the place of the row.
#[test]
fn a_pattern_folder_ahead_has_the_same_rule() {
    for own_stock in [false, true] {
        for (length, wall, want) in ROWS {
            let world = probed_after(length, wall - 60.0, own_stock, First::Block);
            copied(&world, "Wide", [0.0, 1.0, 0.0], (2, 60.0), false);
            let z = probe_target_z(&world);
            assert!((z - want).abs() < 1e-4, "{length} mm, wall Y{wall}, own stock {own_stock}: Z{z}");
        }
    }
}

/// A stock from a model is read as the block of the same size: with the wall 10 mm
/// away, beside the touch, and on the other side of it. Its cuts are kept from the
/// first one, before a setup carries it.
#[test]
fn a_long_model_stock_has_the_heights_of_the_block() {
    for own_stock in [false, true] {
        for folder in [false, true] {
            for (wall, want) in [(10.0, FLOOR), (0.6, FLOOR), (-0.6, 20.0), (-10.0, 20.0)] {
                let place = if folder { wall - 60.0 } else { wall };
                let world = probed_after(2000.0, place, own_stock, First::Bar);
                if folder {
                    copied(&world, "Wide", [0.0, 1.0, 0.0], (2, 60.0), false);
                }
                let z = probe_target_z(&world);
                assert!((z - want).abs() < 1e-4, "wall Y{wall}, own stock {own_stock}, folder {folder}: Z{z}");
            }
        }
    }
}

/// Setup2 takes what Setup1 leaves and cuts nothing. Setup3 has its own stock in the
/// same hold, and the probe.
#[test]
fn a_long_stock_that_one_setup_carries_keeps_its_cuts_for_the_next() {
    for first in [First::Block, First::Bar] {
        for (wall, want) in [(10.0, FLOOR), (0.6, FLOOR), (-0.6, 20.0)] {
            let world = probed_after(2000.0, wall, false, first);
            let mut h = History::default();
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup2"), false).expect("no probe"));
            h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
            h.execute(&world, ActivateSetup::new(&world, Some("Setup3")).expect("Setup3"));
            h.execute(&world, SetStock::new(&world, block(long(2000.0)), at(0.0, 0.0, 0.0)).expect("own stock"));
            if setup_stock::effective(&world, "Setup3") != Some(StockSource::Own) {
                h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::Own).expect("source"));
            }
            h.execute(&world, SetSetupWorkOffset::new(&world, "Setup3", Some(4)).expect("work offset"));
            h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup3"), true).expect("probe"));
            h.execute(&world, RegenerateProgram::new(&world));
            let z = probe_target_z(&world);
            assert!((z - want).abs() < 1e-4, "{first:?}, wall Y{wall}: Z{z}");
        }
    }
}

/// The grid of the stock keeps no cuts, so it does not show the height at the touch,
/// and the probe says why. The slots of 2.5 and 1.9 mm lie between two rows of columns:
/// each column there has the uncut top, and the program posted with Z20 for Z19.6.
#[test]
fn a_height_that_the_long_stock_does_not_show_is_refused_by_name() {
    let thin = |dx: f64, cutter: f64| (Size { dx, dy: 199.4, cutter }, cutter * 0.5);
    for (size, wall) in [thin(3000.0, 2.5), thin(2000.0, 1.9), (long(2000.0), 0.6), (long(2000.0), 10.0)] {
        for own_stock in [false, true] {
            let world = probed_on(size, wall, own_stock, First::RoundedBar);
            let why = GenerateOperation::new(&world, "ProbeWCS1").err().map(|e| e.to_string()).unwrap_or_default();
            let named = ["mm long", "the mesh of the stock has a gap", "Probe work offset"].iter().all(|part| why.contains(part));
            assert!(named && why.contains(&format!("the stock is {}", size.dx as u32 / 100)), "{size:?}, own stock {own_stock}: {why}");
            assert!(post(&world).is_err(), "{size:?}, own stock {own_stock}: no height, no program");
        }
    }
    // The closed model of the same size has its height.
    for (size, wall) in [thin(3000.0, 2.5), thin(2000.0, 1.9)] {
        let z = probe_target_z(&probed_on(size, wall, false, First::Bar));
        assert!((z - FLOOR).abs() < 1e-4, "{size:?}: Z{z}");
    }
}
