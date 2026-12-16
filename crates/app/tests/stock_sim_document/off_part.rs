//! #7052: stock that stands where the model has no surface. A 40 x 40 x 15
//! part in a larger box stock, faced to the part top only: the column
//! verdict over the part reads clean, and the whole uncut outer ring must
//! still be reported, with its amount and location. The same part with
//! the ring cut down by an outside contour is clean. Provenance: our own
//! fixture and arithmetic; no vendor material consulted.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::{cube, Point3, IDENTITY_Q};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::{off_part_readout, simulate_document};
use camcraft_app::units::Unit;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use super::{catalog_tool, face_params};

const TOOL: &str = "EM-1000-4FL";

/// A box stock of `side` x `side` x 20 at the origin, the 40 x 40 x 15
/// part centred in it, and one Face op to the part top (z 15).
fn faced(side: f64) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), rot: IDENTITY_Q };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: side, dy: side, dz: 20.0 }, loc).expect("stock"));
    h.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 15.0))));
    h.execute(&world, CreateOperation::new(&world, "Face1", TOOL, SrcRef::Stock, face_params(15.0)).expect("face"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate face"));
    (world, h)
}

/// An outside contour of the part from its top to its bottom (z 0).
fn contour(world: &World, h: &mut History) {
    let params = OpParams::Contour { floor_stock: 0.0, tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: Height::fixed(25.0),
        top_z: Height::fixed(15.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 5.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false, blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    };
    let cmd = CreateOperation::new(world, "Contour1", TOOL, SrcRef::Entity("part".into()), params);
    h.execute(world, cmd.expect("create contour"));
    h.execute(world, GenerateOperation::new(world, "Contour1").expect("generate contour"));
}

#[test]
fn a_faced_part_with_its_outer_ring_uncut_is_not_clean() {
    let (world, _h) = faced(60.0);
    let sim = simulate_document(&world).expect("a fresh program simulates");
    // The part's own surface is met: the column verdict alone says clean.
    assert!(sim.dev.is_clean(), "rest {} gouge {}", sim.dev.max_rest, sim.dev.max_gouge);
    // The 60 x 60 blank around the 40 x 40 part still stands to z 15.
    let o = &sim.off_part;
    assert!(!sim.is_clean(), "an uncut outer profile is never clean: {o:?}");
    assert_eq!(o.floor, Some(0.0), "{o:?}");
    let ring = 60.0 * 60.0 - 40.0 * 40.0;
    let a2 = sim.dev.cell * sim.dev.cell;
    assert!((o.cells as f64 * a2 - ring).abs() <= 4.0 * 60.0 * sim.dev.cell, "ring area: {} cells of {a2}", o.cells);
    assert!((o.volume - ring * 15.0).abs() <= 15.0 * 4.0 * 60.0 * sim.dev.cell, "ring volume: {}", o.volume);
    assert!((o.max - 15.0).abs() < 1e-9, "{o:?}");
    let at = o.max_at.expect("located");
    assert!(at.x.abs() > 20.0 || at.y.abs() > 20.0, "the worst column is off the part: {at:?}");
    assert!((at.z - 15.0).abs() < 1e-9, "{at:?}");
    let b = o.bounds.expect("bounds");
    for (got, want) in b.iter().zip([-30.0, -30.0, 30.0, 30.0]) {
        assert!((got - want).abs() < 1e-6, "ring bounds {b:?}");
    }
    let line = off_part_readout(o, Unit::Millimeters);
    assert!(line.starts_with(&format!(" OFF-PART {} cells", o.cells)), "{line}");
    assert!(line.contains("above the model bottom"), "{line}");
    let sheet = camcraft_app::setup_sheet::simulate_verdict(&world);
    assert!(sheet.starts_with("SIM: 0 rest cell(s)") && sheet.contains("OFF-PART"), "{sheet}");
}

#[test]
fn a_blank_on_the_part_footprint_faced_to_the_top_is_clean() {
    let (world, _h) = faced(40.0);
    let sim = simulate_document(&world).expect("a fresh program simulates");
    assert!(sim.is_clean(), "{:?}", sim.off_part);
    assert_eq!(sim.off_part.cells, 0);
    assert_eq!(off_part_readout(&sim.off_part, Unit::Millimeters), "");
}

#[test]
fn an_outer_ring_contoured_to_the_part_bottom_is_clean() {
    // 52 x 52: a 6 mm ring, and its corners within the 10 mm cutter's
    // reach of the part's corners (8.5 mm), so one ring of the contour
    // takes it all.
    let (world, mut h) = faced(52.0);
    let before = simulate_document(&world).expect("faced simulates");
    assert!(before.off_part.cells > 0, "the ring stands before the contour");
    contour(&world, &mut h);
    let sim = simulate_document(&world).expect("contoured simulates");
    assert!(sim.dev.is_clean(), "rest {} at {:?}, gouge {} at {:?}", sim.dev.max_rest, sim.dev.max_rest_at, sim.dev.max_gouge, sim.dev.max_gouge_at);
    assert!(sim.is_clean(), "{:?}", sim.off_part);
    assert_eq!(sim.off_part.cells, 0);
}
