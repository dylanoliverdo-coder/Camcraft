//! #9436: a 2D Pocket and a 2D Adaptive with the entry Arc post with the Klartext post for each
//! direction of the first cut. A first cut along X or Y makes the entry one arc in the XZ or YZ
//! plane, which the post writes as L blocks along its chords; an oblique one is chords already.
//! The read-back holds the posted program to the planned path.
//!
//! Provenance: our own fixture, the job of the issue (a 50 x 40 x 22 block, a round pocket 18 mm
//! wide and 2 mm deep, an 8 mm end mill); no vendor material.
//! Gate map: covers app::posting, motion::entry_arc, assets/posts/heidenhain-klartext.cps.

use camcraft_app::commands::{
    AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupMachine, SetSetupPost,
    SetStock,
};
use camcraft_app::geometry::feature::FaceKind;
use camcraft_app::geometry::Point3;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::{model, tools, world::new_world};
use flecs_ecs::prelude::World;

use super::{readback, MILL, POST};

#[path = "../pocket_support/mod.rs"]
mod pocket_support;

const TOOL: &str = "EM-0800-4FL";
const OP: &str = "Pocket1";
const TOP: f64 = 22.0;
const FLOOR: f64 = 20.0;

/// The job of the issue with one operation of `kind`, generated.
fn job(kind: OpType, climbs: bool) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, None, None).unwrap());
    h.execute(&world, SetSetupMachine::builtin(&world, "Setup1", MILL).unwrap());
    h.execute(&world, SetSetupPost::new(&world, "Setup1", Some(PostRef::Named(POST.into()))).unwrap());
    let ring: Vec<(f64, f64)> = (0..128)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 128.0;
            (9.0 * a.cos(), 9.0 * a.sin())
        })
        .collect();
    h.execute(&world, ImportModel::from_mesh("part", pocket_support::block_with_pocket(25.0, 20.0, &ring, FLOOR, TOP)));
    let at = Location { pos: Point3::new(-25.0, -20.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 50.0, dy: 40.0, dz: TOP }, at).unwrap());
    let mut tool = tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).unwrap();
    tool.rpm = 3500.0;
    h.execute(&world, AddTool::new(&world, TOOL, tool).unwrap());

    let part = model::find_by_name(&world, "part").unwrap();
    let floor = model::features_of(&world, &part)
        .unwrap()
        .faces
        .iter()
        .find(|f| matches!(f.kind, FaceKind::Planar) && f.normal[2] > 0.5 && (f.offset - FLOOR).abs() < 1e-6)
        .map(|f| f.id)
        .expect("the pocket floor");
    let source = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(floor) }]);
    let mut params = operation::seed_params(kind.ordinal());
    match &mut params {
        OpParams::Pocket { clearance_z, top_z, bottom_z, stepdown, stepover, entry, climb, .. }
        | OpParams::Adaptive2D { clearance_z, top_z, bottom_z, stepdown, stepover, entry, climb, .. } => {
            (*clearance_z, *top_z, *bottom_z) = (Height::fixed(32.0), Height::fixed(TOP), Height::fixed(FLOOR));
            (*stepdown, *stepover, *entry, *climb) = (2.0, 3.0, Entry3D::Arc, climbs);
        }
        other => panic!("not a pocket kind: {other:?}"),
    }
    h.execute(&world, CreateOperation::new(&world, OP, TOOL, source, params).unwrap());
    h.execute(&world, GenerateOperation::new(&world, OP).unwrap());
    world
}

/// How many arcs of the planned path lie in the XZ or YZ plane.
fn vertical_arcs(world: &World) -> usize {
    let e = model::find_by_name(world, OP).unwrap();
    let path = model::toolpath_of(world, &e).unwrap();
    path.path.moves.iter().filter(|m| m.arc.is_some_and(|a| !a.plane.is_xy())).count()
}

/// Post with climb on and off, read each program back against its plan, and return the count of
/// vertical arcs of the two plans.
fn posts_both_ways(kind: OpType) -> [usize; 2] {
    [true, false].map(|climb| {
        let world = job(kind, climb);
        let problems = readback::post_and_read(&world)
            .unwrap_or_else(|e| panic!("climb {climb}: {e}"))
            .unwrap_or_else(|e| panic!("climb {climb} must post: {e}"));
        assert!(problems.is_empty(), "climb {climb}: {problems:#?}");
        vertical_arcs(&world)
    })
}

#[test]
fn a_pocket_with_an_arc_entry_posts_with_climb_on_and_off() {
    let arcs = posts_both_ways(OpType::Pocket);
    assert!(arcs.iter().any(|n| *n > 0), "one of the two plans has the arc that the post refused: {arcs:?}");
}

#[test]
fn an_adaptive_with_an_arc_entry_posts_with_climb_on_and_off() {
    let arcs = posts_both_ways(OpType::Adaptive2D);
    assert!(arcs.iter().any(|n| *n > 0), "one of the two plans has the arc that the post refused: {arcs:?}");
}
