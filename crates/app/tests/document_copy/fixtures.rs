// Provenance: our own fixtures for the document copy tests (#7054): the
// stepped casting of `keep_law/incoming_stock_deficits.rs` and the
// two-setup block of `carried_fixtures_cache.rs`, made small.
use camcraft_app::accessory::mesh::prism;
use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupRelative, SetStock,
    SetStockSourceOnly,
};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{cube, Mesh, Point3, Triangle};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const MOUTH: f64 = 20.0;
const FLOOR: f64 = 10.0;
const STEP_TOP: f64 = 15.0;
const STEP_Y: f64 = 12.0;
pub const TOOL: &str = "EM-0800-4FL";

fn quad(a: Point3, b: Point3, c: Point3, d: Point3, f: &mut Vec<Triangle>) {
    f.push(Triangle::new(a, b, c));
    f.push(Triangle::new(a, c, d));
}

fn flip(t: &Triangle) -> Triangle {
    Triangle::new(t.a, t.c, t.b)
}

/// A 60 x 60 casting, Z -10..20, already cut down to Z 15 for y >= 12.
fn stepped_casting() -> Mesh {
    let profile = [(-30.0, -10.0), (30.0, -10.0), (30.0, STEP_TOP), (STEP_Y, STEP_TOP), (STEP_Y, MOUTH), (-30.0, MOUTH)];
    Mesh::from_facets(prism(&profile, -30.0, 30.0).expect("casting prism"))
}

/// A 40 x 40 x [0, 20] block with a 20 x 20 blind hole from its top to Z 10.
fn part() -> Mesh {
    let mut f = Vec::new();
    let outer = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, MOUTH));
    f.extend(outer.facets[4..12].iter().cloned());
    let o = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
    let i = [(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)];
    let p = |(x, y): (f64, f64)| Point3::new(x, y, MOUTH);
    for k in 0..4 {
        let n = (k + 1) % 4;
        quad(p(o[k]), p(o[n]), p(i[n]), p(i[k]), &mut f);
    }
    let inner = cube(Point3::new(-10.0, -10.0, FLOOR), Point3::new(10.0, 10.0, MOUTH));
    f.extend(inner.facets[4..12].iter().map(flip));
    f.extend(outer.facets[0..2].iter().cloned());
    f.extend(inner.facets[0..2].iter().map(flip));
    Mesh::from_facets(f)
}

/// A milled bore of the blind hole, radius `radius`, to `floor`.
pub fn bore(radius: f64, floor: f64) -> OpParams {
    OpParams::Bore {
        strategy: Default::default(),
        pass_start: camcraft_app::machining2d::PassStart::Auto,
        break_through: None,
        links: camcraft_app::links::Links::PLANAR,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        clearance_z: Height::fixed(40.0),
        retract_z: None,
        top_z: Height::fixed(MOUTH),
        bottom_z: None,
        stock_to_leave: 0.0,
        stepdown: 5.0,
        feed: 500.0,
        plunge_feed: 150.0,
        climb: true,
        tolerance: 0.01,
        picks: Default::default(),
        holes: vec![Hole { xy: Point2::new(0.0, 0.0), radius, entry_z: MOUTH, floor_z: floor, through: false, stepped: false }],
    }
}

pub fn op(world: &World, h: &mut History, name: &str, tool: &str, src: SrcRef, params: OpParams) {
    h.execute(world, CreateOperation::new(world, name, tool, src, params).expect("create op"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate op"));
}

/// The casting as the stock's source, marked raw stock only; with
/// `acknowledge`, its inherited deficits are acknowledged for the session.
pub fn casting(acknowledge: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("casting", stepped_casting()));
    h.execute(&world, ImportModel::from_mesh("part", part()));
    let shape = StockShape::FromModel { source: "casting".into() };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, SetStockSourceOnly::with_inherited_deficits(&world, true, acknowledge).expect("mark"));
    (world, h)
}

/// [`casting`] and a legal bore of the blind hole.
pub fn casting_job(acknowledge: bool) -> World {
    let (world, mut h) = casting(acknowledge);
    op(&world, &mut h, "Op1", TOOL, SrcRef::Entity("part".into()), bore(8.0, FLOOR));
    world
}

const SMALL: &str = "EM-0600-4FL";

fn contour() -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(12.0),
        retract_z: Height::fixed(8.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 2.5,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

pub fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 4.0,
        clearance_z: Height::fixed(30.0),
        cut_z: Height::fixed(8.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// A part in a 100 mm block: Setup1 faces it to Z 8; Setup2, "same as"
/// Setup1 and declaring a 10 mm block, contours the part on the stock
/// that Setup1 leaves (a carried body).
pub fn two_setups() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))));
    let at = Location { pos: Point3::new(5.0, 5.0, -5.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 15.0 }, at).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == SMALL).map(|(_, t)| t).expect("tool");
    h.execute(&world, AddTool::new(&world, SMALL, tool).expect("add tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    op(&world, &mut h, "Face1", SMALL, SrcRef::Stock, face());
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0; 3]).expect("same as"));
    let at = Location { pos: Point3::new(5.0, 5.0, -5.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 10.0 }, at).expect("Setup2 stock"));
    op(&world, &mut h, "Contour2", SMALL, SrcRef::Entity("part".into()), contour());
    (world, h)
}
