//! #8959: two holes at the floor of two wells, joined by a trench as wide as
//! the drill needs. The hole-to-hole rapid rides at Z12, 18 mm under the stock
//! top: the tip is in the air that the Slots cut, and a holder or a shank wider
//! than the trench goes through its walls. Verify must name it and the post
//! must refuse it. A tool that fits the trench, and a hop over the stock, post.
//!
//! Provenance: the job of the issue, our own synthetic fixture (a 100 x 40 x 30
//! block); no vendor material.
//!
//! Gate map (#8959): covers app::operation (clearance_stock's re-read),
//! sim::verify (prior_traverse), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use flecs_ecs::prelude::World;

fn catalog_tool(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog")
}

fn slot(x0: f64, x1: f64, width: f64) -> OpParams {
    OpParams::Slot {
        links: camcraft_app::links::Links::PLANAR,
        a: Point2::new(x0, 0.0),
        b: Point2::new(x1, 0.0),
        width,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(50.0),
        retract_z: None,
        top_z: Height::fixed(30.0),
        bottom_z: Height::fixed(10.0),
        stepdown: 4.0,
        stepover: 2.4,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}

fn hole(x: f64) -> Hole {
    Hole { xy: Point2::new(x, 0.0), radius: 3.0, entry_z: 10.0, floor_z: 8.0, through: false, stepped: false }
}

fn drill(hop: Option<f64>) -> OpParams {
    OpParams::Drill {
        clearance_z: Height::fixed(55.0),
        retract_z: hop.map(Height::fixed),
        top_z: Height::fixed(12.0),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 90.0,
        holes: vec![hole(-30.0), hole(30.0)],
        cross: vec![],
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    }
}

/// The issue's job with the drill's stack `stack` = (shank diameter, shank
/// length, holder diameter) over an 8 mm flute, hopping at `hop`.
fn job(stack: (f64, f64, f64), hop: Option<f64>) -> World {
    let (shank_d, shank_len, holder_d) = stack;
    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let shaped = Tool { flute_len: 8.0, shank_d, shank_len, holder_d, holder_len: 25.0, ..catalog_tool("DR-0600") };
    // 30 mm of flute: the holder of the mill itself stays over the block (#9000).
    let mill = Tool { flute_len: 30.0, shank_d: 6.0, shank_len: 30.0, ..catalog_tool("EM-0600-4FL") };
    for (name, tool) in [("Mill", mill), ("Drill", shaped)] {
        history.execute(&world, AddTool::new(&world, name, tool).expect("tool"));
    }
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 6.0))));
    let mut add = |name: &str, tool: &str, src: SrcRef, params: OpParams| {
        history.execute(&world, CreateOperation::new(&world, name, tool, src, params).unwrap_or_else(|e| panic!("{name}: {e:?}")));
        history.execute(&world, GenerateOperation::new(&world, name).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    };
    for (name, x0, x1, width) in [("Slot1", -30.0, 30.0, 8.0), ("Slot2", -31.0, -29.0, 26.0), ("Slot3", 29.0, 31.0, 26.0)] {
        add(name, "Mill", SrcRef::Stock, slot(x0, x1, width));
    }
    add("Drill1", "Drill", SrcRef::Entity("part".into()), drill(hop));
    world
}

/// The findings of the drill, the hole-to-hole rapid with its height, and
/// what the post says.
fn read(world: &World) -> (Vec<Warning>, (usize, f64), Result<(), String>) {
    let e = model::find_by_name(world, "Drill1").expect("op");
    let tp = model::toolpath_of(world, &e).expect("path");
    let long = |m: &camcraft_app::cl::Move| m.kind == MoveKind::Rapid && (m.to.x - m.from.x).abs() > 50.0;
    let link = tp.path.moves.iter().position(long).expect("a hole-to-hole rapid");
    let z = tp.path.moves[link].from.z.min(tp.path.moves[link].to.z);
    (tp.warnings.clone(), (link, z), posting::post_setup_unwritten(world).map(|_| ()).map_err(|e| format!("{e:?}")))
}

const HOLDER: (f64, f64, f64) = (6.0, 4.0, 20.0);
const SHANK: (f64, f64, f64) = (12.0, 30.0, 12.0);
const NARROW: (f64, f64, f64) = (6.0, 30.0, 6.0);

#[test]
fn a_holder_or_a_shank_through_the_trench_walls_holds_the_post() {
    for (name, stack) in [("holder", HOLDER), ("shank", SHANK)] {
        let (warns, (link, z), posted) = read(&job(stack, Some(12.0)));
        assert_eq!(z, 12.0, "{name}: the hop rides at Retract");
        assert_eq!(warns, vec![Warning::ShankHit { at: link, part: false, point: None, short_mm: 0.0 }], "{name}");
        let refusal = posted.expect_err(name);
        assert!(refusal.contains("shank/holder at move"), "{name}: {refusal}");
    }
}

#[test]
fn a_tool_that_fits_the_trench_and_a_hop_over_the_stock_post() {
    for (name, stack, hop, z) in [
        ("narrow at Z12", NARROW, Some(12.0), 12.0),
        ("holder with no hop", HOLDER, None, 55.0),
        ("shank with no hop", SHANK, None, 55.0),
        ("holder 1 mm over the stock", HOLDER, Some(31.0), 31.0),
    ] {
        let (warns, (_, at), posted) = read(&job(stack, hop));
        assert_eq!((at, warns), (z, vec![]), "{name}");
        assert!(posted.is_ok(), "{name}: {posted:?}");
    }
}
