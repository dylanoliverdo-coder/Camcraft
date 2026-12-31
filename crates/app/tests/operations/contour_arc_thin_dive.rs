//! #9115: the Arc entry of a 2D Contour by a tool that is not centre-cutting,
//! under stock that stands over Top Z by no more than the plunge height. The
//! sweep limit leaves an axial drop to the start of the arc. That drop was in
//! the stock, up to 3.660 mm deep, and the job posted with an empty gate.
//!
//! Gate map (#9115): covers app::operation (generate, top_stock), app::posting,
//! motion::machining2d (contour_entry_arc, contour_arc_lane).
//!
//! Provenance: published CAM practice (axial plunges by non-centre-cutting
//! cutters only clear of stock); our own fixtures.

use flecs_ecs::prelude::World;

use super::common::solid_part::{cap, rect, walls};

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Mesh;
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::{Location, Operation};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_motion::approach::CENTER_CUT_REFUSAL;

pub(super) const TOOL: &str = "EM-1000-4FL";
pub(super) const TOP: f64 = 25.0;

/// A block to Top Z in a box stock to `stock`, and its contour to Z24 with an
/// Arc entry of 30 degrees. The tool is centre-cutting where `cc` says so.
pub(super) fn job(stock: f64, cc: bool) -> (World, History, Operation) {
    let world = new_world();
    let mut h = History::default();
    let mut f = Vec::new();
    let o = rect(-20.0, -20.0, 20.0, 20.0);
    walls(&o, 0.0, TOP, true, &mut f);
    cap(&o, None, 0.0, false, &mut f);
    cap(&o, None, TOP, true, &mut f);
    h.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(f)));
    let shape = StockShape::Box { dx: 90.0, dy: 90.0, dz: stock };
    h.execute(&world, SetStock::new(&world, shape, Location::default()).expect("stock"));
    let em = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, Tool { center_cutting: cc, ..em }).expect("tool"));
    let mut links = Links::PLANAR;
    links.approach.plunge_height = 5.0;
    links.approach.arc_sweep = 30.0;
    let params = OpParams::Contour {
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(stock + 10.0),
        retract_z: Height::fixed(stock + 5.0),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(24.0),
        stepdown: 5.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Arc,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
        floor_stock: 0.0,
    };
    let op = Operation {
        tool: TOOL.into(),
        src: SrcRef::Entity("part".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None,
    };
    (world, h, op)
}

/// The ends of the dives of the posted path, or the refusal at generation.
fn post(stock: f64, cc: bool) -> Result<Vec<f64>, String> {
    let (world, mut h, op) = job(stock, cc);
    let (t, _) = operation::generate(&world, &op, "OP").map_err(|e| e.to_string())?;
    h.execute(&world, CreateOperation::new(&world, "OP", TOOL, op.src.clone(), op.params.clone()).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "OP").expect("generate"));
    posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("stock Z{stock}, centre-cutting {cc}: held: {e}"));
    Ok(t.moves.iter().filter(|m| m.kind == MoveKind::Plunge).map(|m| m.to.z).collect())
}

#[test]
fn the_arc_entry_refuses_a_plunge_into_stock_that_no_rapid_dives_into() {
    for stock in [27.0, 28.0, 30.0] {
        match post(stock, false) {
            Err(e) => assert!(e.contains(CENTER_CUT_REFUSAL), "stock Z{stock}: expected {CENTER_CUT_REFUSAL}, got: {e}"),
            Ok(ends) => panic!("stock Z{stock}: the job posts, and its dives end at {ends:?}"),
        }
    }
}

#[test]
fn the_same_job_posts_with_a_centre_cutting_tool_or_with_the_drop_in_air() {
    for (stock, cc, end) in [(27.0, true, 26.339_746), (28.0, true, 26.339_746), (30.0, true, 26.339_746), (TOP, false, 25.339_746)] {
        let ends = post(stock, cc).unwrap_or_else(|e| panic!("stock Z{stock}, centre-cutting {cc}: {e}"));
        assert!(ends.iter().any(|z| (z - end).abs() < 1e-3), "stock Z{stock}: a dive ends at Z{end}: {ends:?}");
    }
}

#[path = "contour_arc_faced_stock.rs"]
mod contour_arc_faced_stock;
#[path = "contour_arc_replan_reach.rs"]
mod contour_arc_replan_reach;
