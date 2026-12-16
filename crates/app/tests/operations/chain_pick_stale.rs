//! #6962: a Run pick and an Alt (segment) pick store `FeatureSel::Chain`.
//! The staleness check resolves that id the way the generator does, so an
//! unrelated stale cause (a tool change) reads the general reason, and
//! only a pick that is really gone reads "no longer exists".
//! Provenance: our own fixtures (`pocket_support::block_with_pocket`).

use super::pocket_support;
use camcraft_app::commands::{
    AddTool, ChangeTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock, UpdateModel,
};
use camcraft_app::geometry::{Point3, cube, feature};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const GENERAL: &str = "the geometry or tool inputs changed since it was generated";

#[derive(Clone, Copy)]
enum Pick {
    Run,
    Segment,
}

fn params() -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(10.0),
        retract_z: Height::fixed(8.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(2.5),
        stepdown: 5.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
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

fn tool(d: f64) -> camcraft_app::tools::Tool {
    let mut t = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    t.diameter = d;
    t
}

/// A chain id that is a run (or a lone edge) and no tangent chain id.
fn pick_id(world: &World, kind: Pick) -> u64 {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let chain_ids: Vec<u64> = feature::chains(&f).iter().map(|c| c.id).collect();
    match kind {
        Pick::Run => feature::edge_runs(&f).iter().map(|c| c.id).find(|id| !chain_ids.contains(id)),
        Pick::Segment => (0..f.edges.len() as u32)
            .filter_map(|i| feature::singleton_chain_id(&f, i))
            .find(|id| !chain_ids.contains(id)),
    }
    .expect("the model has a pick that is no tangent chain")
}

fn pocket() -> camcraft_app::geometry::Mesh {
    pocket_support::block_with_pocket(30.0, 20.0, &pocket_support::rounded_rect(15.0, 10.0, 5.0, 8), 2.0, 5.0)
}

/// A generated (Ok) Contour on the pick, a tool change, and its reading.
fn stale_after_tool_change(kind: Pick) -> (World, History, Option<String>) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", pocket()));
    let loc = Location { pos: Point3::new(0.0, 0.0, 0.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 60.0, dz: 5.0 }, loc).expect("stock"));
    h.execute(&world, AddTool::new(&world, "T1", tool(1.0)).expect("tool"));
    let id = pick_id(&world, kind);
    let src = SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Chain(id) }]);
    h.execute(&world, CreateOperation::new(&world, "C1", "T1", src, params()).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "C1").expect("generate"));
    let e = model::find_by_name(&world, "C1").expect("op");
    assert_eq!(operation::status_of(&world, &e), OpStatus::Ok);
    h.execute(&world, ChangeTool::new(&world, "T1", tool(1.5)).expect("edit"));
    assert_eq!(operation::status_of(&world, &e), OpStatus::Stale);
    let why = operation::stale_reason(&world, &e);
    (world, h, why)
}

#[test]
fn a_run_pick_reads_the_general_reason_after_a_tool_change() {
    let (_w, _h, why) = stale_after_tool_change(Pick::Run);
    assert_eq!(why.as_deref(), Some(GENERAL));
}

#[test]
fn an_alt_segment_pick_reads_the_general_reason_after_a_tool_change() {
    let (_w, _h, why) = stale_after_tool_change(Pick::Segment);
    assert_eq!(why.as_deref(), Some(GENERAL));
}

fn gone_after_model_update(kind: Pick) {
    let (world, mut h, _) = stale_after_tool_change(kind);
    let cmd = UpdateModel::new(&world, "part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))).expect("model");
    h.execute(&world, cmd);
    let e = model::find_by_name(&world, "C1").expect("op");
    let why = operation::stale_reason(&world, &e).expect("stale");
    assert!(why.contains("no longer exists"), "a vanished pick is named: {why}");
}

#[test]
fn a_vanished_run_pick_still_reads_no_longer_exists() {
    gone_after_model_update(Pick::Run);
}

#[test]
fn a_vanished_alt_segment_pick_still_reads_no_longer_exists() {
    gone_after_model_update(Pick::Segment);
}
