//! #5978: a 2D Contour tab taller than the cut depth is refused when the
//! command is made, on create, on a parameter edit, and on a document
//! whose stored numbers already say so (at generate).
//! Provenance: our own tab law; our own fixtures.
//!
//! Gate map: covers app::operation (heights_sel, generate), app::commands.

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, History, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const TOOL: &str = "EM-1000-4FL";

fn world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 5.0 }, loc).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    (world, h)
}

/// Top 5, bottom 0 (a cut depth of 5), clearance 10 above the top.
fn contour(tab_count: u32, tab_height: f64) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(15.0),
        retract_z: Height::fixed(7.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 2.5,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count,
        tab_width: 5.0,
        tab_height,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

const WHY: &str = "tab height 14.7 mm is more than the cut depth 5 mm (top minus bottom)";

#[test]
fn the_create_and_edit_doors_refuse_a_tab_taller_than_the_cut() {
    let (world, mut h) = world();
    let why = CreateOperation::new(&world, "tall", TOOL, SrcRef::Stock, contour(2, 14.7))
        .err()
        .expect("refused")
        .to_string();
    assert!(why.contains(WHY), "{why}");

    // A tab as tall as the cut, and a tall tab height with no tabs, pass.
    for (name, params) in [("full", contour(2, 5.0)), ("none", contour(0, 14.7))] {
        h.execute(&world, CreateOperation::new(&world, name, TOOL, SrcRef::Stock, params).expect("accepted"));
    }
    let why = EditOperationParams::new(&world, "full", contour(2, 14.7))
        .err()
        .expect("refused")
        .to_string();
    assert!(why.contains(WHY), "{why}");
}

/// A document that already holds the tall tab gets no path.
#[test]
fn generate_refuses_a_stored_tall_tab() {
    let (world, _h) = world();
    let op = Operation {
        tool: TOOL.into(),
        src: SrcRef::Stock,
        params: contour(2, 14.7),
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    let why = operation::generate(&world, &op, "").map(|_| ()).expect_err("no path").to_string();
    assert!(why.contains(WHY), "{why}");
}
