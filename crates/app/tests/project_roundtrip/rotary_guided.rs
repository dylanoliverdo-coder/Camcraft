//! Rotary Guided's file grammar (#6462): the `rotary_guided` arm
//! round-trips byte-identically, its optional keys (stepover, retract
//! radius, lateral shift, axial window, stated axis) ride the file
//! only when stated, a file without the kind reads as it always did,
//! and the sane door refuses an inverted window at the loader.
//!
//! Provenance: our own file format; nothing of vendor binaries.

use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::project::{self, ProjectError};
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn guided(stated: bool) -> OpParams {
    OpParams::RotaryGuided {
        tolerance: 0.02,
        stepover: stated.then_some(0.8),
        clearance_z: Height::fixed(30.0),
        retract_z: stated.then(|| Height::fixed(18.0)),
        feed: 700.0,
        plunge_feed: 150.0,
        climb: !stated,
        lateral_shift: if stated { 1.5 } else { 0.0 },
        axial_window: stated.then_some([-12.5, 40.0]),
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 45.0,
        stated_axis: stated.then_some([1.0, 0.0, 0.0]),
    }
}

fn doc() -> World {
    let world = new_world();
    let mut h = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    let part = cube(Point3::new(-20.0, -5.0, -5.0), Point3::new(20.0, 5.0, 5.0));
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(part.facets.to_vec())));
    for (name, stated) in [("RG1", true), ("RG2", false)] {
        let op = CreateOperation::new(&world, name, "BN-0600", SrcRef::Entity("part".into()), guided(stated));
        h.execute(&world, op.expect("create"));
    }
    world
}

fn params(world: &World, name: &str) -> OpParams {
    let e = model::find_by_name(world, name).expect("op");
    model::operation_of(world, &e).expect("operation").params
}

#[test]
fn the_rotary_guided_arm_round_trips_and_writes_only_what_is_stated() {
    let world = doc();
    let first = project::save_text(&world).expect("save");
    let world2 = new_world();
    project::open(&world2, &first).expect("the rotary_guided arm reads");
    assert_eq!(params(&world2, "RG1"), guided(true), "every stated number reads back");
    assert_eq!(params(&world2, "RG2"), guided(false), "every default reads back");
    let second = project::save_text(&world2).expect("resave");
    assert_eq!(first, second, "the arm round-trips byte-identically");
    assert_eq!(first.matches("\"rotary_guided\"").count(), 2, "{first}");
    for key in ["\"stepover\"", "\"retract_z\"", "\"lateral_shift\"", "\"axial_window\"", "\"stated_axis\""] {
        assert_eq!(first.matches(key).count(), 1, "{key} rides only where stated: {first}");
    }
    // The sane door at the loader: a window whose start is past its
    // end is refused by name, never machined as an empty area.
    let bad = first.replacen("-12.5", "60.0", 1);
    assert_ne!(bad, first, "the fixture states the window start");
    assert!(matches!(project::open(&new_world(), &bad), Err(ProjectError::Corrupt(_))), "an inverted window must not load");
}
