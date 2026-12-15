//! #5441: a DXF profile imported into a 3+2 setup lies on that setup's
//! own top plane. The stock is copied from the model in the first setup,
//! carried to the second setup and turned there with the part alignment
//! (A -90), so the old top face stands on its side. The profile lies on
//! the top of the turned stock, flat, at the XY origin of the stock as it
//! was before the turn. A plain 3-axis setup is unchanged, and a setup
//! with no plane to place on is refused by name.
//!
//! Gate map: covers app::sketch (stock_face, world_pose), app::commands
//! (ImportDxf, AlignPartToSetup, CreateSetup, SetStock).
//!
//! Provenance: our own placement law (issue 5441); standard rigid-body
//! math. No vendor material.

use flecs_ecs::prelude::*;

use camcraft_app::commands::{AlignPartToSetup, CreateSetup, DxfOptions, History, ImportDxf, ImportModel, ImportSvg, SetStock};
use camcraft_app::geometry::{Point3, cube, quat_rotate_point, transform_point};
use camcraft_app::schema::{Facets, Location};
use camcraft_app::sketch;
use camcraft_app::stock::StockShape;
use camcraft_app::units::Unit;
use camcraft_app::world::new_world;

/// One LINE from (-200, 0) to (200, 0): the "fence" of the reproduction.
const FENCE: &[u8] = b"0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n-200\n20\n0\n11\n200\n21\n0\n0\nENDSEC\n0\nEOF\n";

fn opts(name: &str) -> DxfOptions {
    DxfOptions { units: Some(Unit::Millimeters), join_tolerance: None, name: Some(name.to_owned()) }
}

/// A part 100 x 40 x 60 (x -50..50, y -20..20, z 0..60), its stock copied
/// from it in Setup1, and Setup2 made from Setup1. With `turn`, Setup2
/// turns the part -90 about X about its centre (0, 0, 30): the carried
/// stock then spans y -30..30 and z 10..50, so its top is Z 50.
fn two_setups(turn: bool) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("Part", cube(Point3::new(-50.0, -20.0, 0.0), Point3::new(50.0, 20.0, 60.0))));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    let stock = StockShape::FromModel { source: "Part".into() };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock from the model"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    if turn {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", [-90.0, 0.0, 0.0]).expect("A -90"));
    }
    world
}

fn import(world: &World, setup: &str, name: &str) -> Location {
    let cmd = ImportDxf::from_bytes(world, Some(setup), "fence.dxf", FENCE, &opts(name)).expect("the fence imports");
    let mut h = History::default();
    h.execute(world, cmd);
    let (entity, _) = sketch::find(world, name).expect("the profile is in the document");
    sketch::world_pose(world, &entity).expect("the profile has a place")
}

fn near(a: Point3, b: [f64; 3], what: &str) {
    let ok = (a.x - b[0]).abs() < 1e-9 && (a.y - b[1]).abs() < 1e-9 && (a.z - b[2]).abs() < 1e-9;
    assert!(ok, "{what}: {a:?} != {b:?}");
}

/// The reproduction of #5441: the line along X lands on the top of the
/// turned stock (Z 50, Y 0), flat - not on the side plane at the height
/// of the old top seen through the turn.
#[test]
fn a_dxf_in_a_3plus2_setup_lies_on_the_setups_top_plane() {
    let world = two_setups(true);
    let stock = camcraft_app::setup::stock_entity(&world, Some("Setup2")).expect("Setup2 has a stock");
    let at = camcraft_app::model::transform_of(&world, &stock).expect("a stock pose");
    let up = quat_rotate_point(at.rot, Point3::new(0.0, 0.0, 1.0));
    assert!(up.z.abs() < 1e-9, "the carried stock is turned on its side: {up:?}");

    let pose = import(&world, "Setup2", "Fence");
    let start = transform_point(Point3::new(-200.0, 0.0, 0.0), pose.pos, pose.rot);
    let end = transform_point(Point3::new(200.0, 0.0, 0.0), pose.pos, pose.rot);
    near(start, [-200.0, 0.0, 50.0], "the start lies on the setup top");
    near(end, [200.0, 0.0, 50.0], "the end lies on the setup top");
    let normal = quat_rotate_point(pose.rot, Point3::new(0.0, 0.0, 1.0));
    assert!(normal.z > 1.0 - 1e-9, "the profile is flat in the setup frame: {normal:?}");
}

/// A plain 3-axis setup keeps its placement: the stock's own top (Z 60)
/// at the stock origin, unturned - in both setups when none is turned.
#[test]
fn a_dxf_in_a_plain_3_axis_setup_keeps_the_stock_top() {
    let world = two_setups(false);
    for (setup, name) in [("Setup1", "Fence1"), ("Setup2", "Fence2")] {
        let pose = import(&world, setup, name);
        near(pose.pos, [0.0, 0.0, 60.0], setup);
        assert_eq!(pose.rot, [0.0, 0.0, 0.0, 1.0], "{setup}: unturned");
    }
    let turned = two_setups(true);
    near(import(&turned, "Setup1", "Fence1").pos, [0.0, 0.0, 60.0], "Setup1 beside a turned Setup2");
}

/// No plane, no place: a missing setup and a model stock tilted without
/// an alignment that explains the tilt are refused by name at the command.
#[test]
fn a_dxf_with_no_setup_plane_is_refused_by_name() {
    let world = two_setups(true);
    let missing = ImportDxf::from_bytes(&world, Some("Nope"), "fence.dxf", FENCE, &opts("F"));
    assert!(matches!(&missing, Err(e) if e.to_string().contains("Nope")), "missing setup named");

    let tilted = new_world();
    let mut h = History::default();
    h.execute(&tilted, ImportModel::from_mesh("Part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0))));
    let half = (-45.0_f64).to_radians() / 2.0;
    let at = Location { pos: Point3::ZERO, rot: [half.sin(), 0.0, 0.0, half.cos()] };
    h.execute(&tilted, SetStock::new(&tilted, StockShape::FromModel { source: "Part".into() }, at).expect("tilted stock"));
    assert_eq!(sketch::stock_face(&tilted, None), Err(sketch::NO_TOP_FACE));
    let refused = ImportDxf::from_bytes(&tilted, None, "fence.dxf", FENCE, &opts("F"));
    assert!(matches!(&refused, Err(e) if e.to_string().contains("no flat top face")), "tilt refused by name");
}

/// A model stock turned by its alignment but with no mesh left has no top
/// to place on: refused with `NO_STOCK_TOP`, not "no stock".
#[test]
fn a_dxf_on_a_turned_stock_with_no_mesh_is_refused_as_no_stock_top() {
    let world = two_setups(true);
    let stock = camcraft_app::setup::stock_entity(&world, Some("Setup2")).expect("Setup2 has a stock");
    stock.entity_view(&world).remove(Facets::id());
    assert_eq!(sketch::stock_face(&world, Some("Setup2")), Err(sketch::NO_STOCK_TOP));
    let refused = ImportDxf::from_bytes(&world, Some("Setup2"), "fence.dxf", FENCE, &opts("F"));
    assert!(matches!(&refused, Err(e) if e.to_string().contains("no finite top")), "no top refused by name");
}

/// The SVG import names the real reason when the stock has no flat top
/// face (a tilted model stock), not "has no stock".
#[test]
fn an_svg_on_a_tilted_stock_names_the_missing_top_face() {
    let tilted = new_world();
    let mut h = History::default();
    h.execute(&tilted, ImportModel::from_mesh("Part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(10.0, 10.0, 10.0))));
    let half = (-45.0_f64).to_radians() / 2.0;
    let at = Location { pos: Point3::ZERO, rot: [half.sin(), 0.0, 0.0, half.cos()] };
    h.execute(&tilted, SetStock::new(&tilted, StockShape::FromModel { source: "Part".into() }, at).expect("tilted stock"));
    let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"><path d=\"M0 0 L10 0\"/></svg>";
    let refused = ImportSvg::from_bytes(&tilted, None, "a.svg", svg, &opts("S"));
    assert!(
        matches!(&refused, Err(e) if e.to_string().contains("no flat top face") && !e.to_string().contains("has no stock")),
        "the SVG refusal names the top face"
    );
}
