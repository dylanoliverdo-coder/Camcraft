//! #6545: the program sim's gouge refusal names the operations whose moves
//! reach the convicted cell, and a Drill that breaks through a web into a
//! counterbore the model already removes is no gouge at all.
//!
//! Gate map (#6545): covers app::posting (sim_clause) through
//! app::posting_sim (the gouge clause and its op naming) and
//! app::stock_sim (the column verdict).
//!
//! Provenance: our own plate fixture, a 40 mm block with a hole from the top
//! that opens into a wider counterbore from the bottom (round holes as
//! inscribed n-gons, as an import hands them over). The issue's own MCP run
//! of the public plate found the false-gouge guess wrong (see the decision
//! file); no vendor material.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Mesh;
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::posting::sim_clause;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

mod common;
use common::solid_part::{cap, circle, rect, walls};

/// Plate 40 x 40 x 15: a Ø5.5 hole from the top (web 8.25..15) opening into a
/// Ø9 counterbore from the bottom (0..8.25); a blind hole when `blind`.
fn plate(blind: bool) -> Mesh {
    let o = rect(-20.0, -20.0, 20.0, 20.0);
    let h = circle((0.0, 0.0), 2.75, 96);
    let cb = circle((0.0, 0.0), 4.5, 96);
    let mut f = Vec::new();
    walls(&o, 0.0, 15.0, true, &mut f);
    cap(&o, Some(&h), 15.0, true, &mut f);
    walls(&h, 8.25, 15.0, false, &mut f);
    if blind {
        cap(&h, None, 8.25, true, &mut f);
        cap(&o, None, 0.0, false, &mut f);
    } else {
        cap(&cb, Some(&h), 8.25, false, &mut f);
        walls(&cb, 0.0, 8.25, false, &mut f);
        cap(&o, Some(&cb), 0.0, false, &mut f);
    }
    Mesh::from_facets(f)
}

fn drill_op(at: (f64, f64), through: bool, bottom: Option<f64>) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(22.0),
        bottom_z: bottom.map(Height::fixed),
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 130.0,
        plunge_feed: 100.0,
        holes: vec![Hole {
            xy: Point2::new(at.0, at.1),
            radius: 2.75,
            entry_z: 15.0,
            floor_z: if through { 0.0 } else { 8.25 },
            through,
            stepped: false,
        }],
        cross: Vec::new(),
        picks: Default::default(),
    }
}

fn world_with(mesh: Mesh) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", mesh));
    let loc = Location { pos: camcraft_app::geometry::Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 22.0 }, loc).expect("stock"));
    let mut t = catalog().into_iter().find(|(n, _)| *n == "DR-0550").map(|(_, t)| t).expect("catalog");
    t.flute_len = 30.0; // reach past the 15 mm part: the reach law speaks first otherwise
    h.execute(&world, AddTool::new(&world, "DR-0550", t).expect("tool"));
    (world, h)
}

fn add(world: &World, h: &mut History, name: &str, params: OpParams) {
    h.execute(world, CreateOperation::new(world, name, "DR-0550", SrcRef::Entity("part".into()), params).expect("create"));
    h.execute(world, GenerateOperation::new(world, name).expect("generate"));
    let e = model::find_by_name(world, name).expect("op");
    assert!(model::toolpath_of(world, &e).is_some(), "{name} carries a cached path");
}

#[test]
fn a_through_drill_that_breaks_into_the_modelled_counterbore_is_no_gouge() {
    let (world, mut h) = world_with(plate(false));
    add(&world, &mut h, "D1", drill_op((0.0, 0.0), true, None));
    let clause = sim_clause(&world);
    assert_eq!(clause.problem, None, "the drill exits into volume the model removes: {clause:?}");
}

#[test]
fn a_drill_off_its_hole_is_a_gouge_that_names_its_operation_and_position() {
    let (world, mut h) = world_with(plate(false));
    add(&world, &mut h, "D1", drill_op((6.0, 0.0), true, None));
    let problem = sim_clause(&world).problem.expect("a cut into the web is refused");
    assert!(problem.starts_with("gouge: program cuts below the model in "), "{problem}");
    assert!(problem.contains(" at ("), "the position stays: {problem}");
    assert!(problem.contains("reached by D1"), "the operation is named: {problem}");
}

#[test]
fn a_drill_past_a_blind_floor_names_its_operation() {
    let (world, mut h) = world_with(plate(true));
    add(&world, &mut h, "D1", drill_op((0.0, 0.0), false, Some(5.0)));
    let problem = sim_clause(&world).problem.expect("a cut under the blind floor is refused");
    assert!(problem.contains("reached by D1"), "{problem}");
}

#[test]
fn only_the_operation_that_reaches_the_cell_is_named() {
    let (world, mut h) = world_with(plate(false));
    add(&world, &mut h, "D2", drill_op((0.0, 0.0), true, None));
    add(&world, &mut h, "D1", drill_op((6.0, 0.0), true, None));
    let problem = sim_clause(&world).problem.expect("the off-hole drill is refused");
    assert!(problem.contains("reached by D1"), "{problem}");
    assert!(!problem.contains("D2"), "the clean drill is not blamed: {problem}");
}
