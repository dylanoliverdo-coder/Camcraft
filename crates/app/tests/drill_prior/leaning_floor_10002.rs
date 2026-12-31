//! #10002, the pre-read of PR #10055: an upright operation after a leaning cut, with its hop at
//! the floor of that cut, in a stock that comes from a model and is carried into a second setup.
//! The ball leans 45 degrees to -Y on a top edge of a thin plate, 4 mm under the stock top. The
//! holes are on the +Y side, where the ball took nothing. A hop at the floor of the leaning cut
//! goes through 4 mm of metal there: the generation refuses the operation before the laws of
//! verify read it, and nothing posts. In the first setup the same holes with their hop over the
//! stock post. The laws of verify are pinned in `camcraft-sim` (`rapid_stack_lean_excess_tests`).
//!
//! Provenance: our own synthetic fixture (a plate of 0.4 mm that stands past a 40 x 40 x 44
//! block); no vendor material.
//!
//! Gate map (#10002): covers app::operation (a hop in uncut stock), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{Move, MoveKind};
use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, LoadMachine, SetSetupStockSource, SetStock, SetStockSourceOnly};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::feature;
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::verify::Warning;
use flecs_ecs::prelude::World;

use super::low_hop_beside_9001::{catalog_tool, drill};

/// The top of the plate, and the floor of the leaning cut; the stock stands to Z 44.
const TOP: f64 = 40.0;
const STOCK_TOP: f64 = 44.0;
/// Half the width of the plate.
const HALF: f64 = 0.2;
/// The holes: 2 mm wide, clear of the plate and out of the reach of the leaning ball.
const HOLE_Y: f64 = 1.5;
const HOLE_R: f64 = 1.0;
/// Over the floor by less than the mesh error of a stock from a model (0.005 mm).
const NEAR: f64 = 0.002;

/// The stock from a model with the plate in it, in the first setup or carried into a second one.
fn world_of(carried: bool) -> (World, History) {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    let blank: Mesh = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, STOCK_TOP));
    h.execute(&world, ImportModel::from_mesh("blank", blank));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "blank".into() }, Default::default()).expect("stock"));
    h.execute(&world, SetStockSourceOnly::new(&world, true).expect("raw stock only"));
    h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine"));
    h.execute(&world, AddTool::new(&world, "Ball", catalog_tool("BN-0600")).expect("ball"));
    let small = Tool { diameter: 2.0 * HOLE_R, shank_d: 2.0 * HOLE_R, flute_len: 30.0, shank_len: 30.0, ..catalog_tool("DR-0600") };
    h.execute(&world, AddTool::new(&world, "Small", small).expect("small"));
    let plate: Mesh = cube(Point3::new(-30.0, -HALF, 0.0), Point3::new(30.0, HALF, TOP));
    h.execute(&world, ImportModel::from_mesh("part", plate));
    if carried {
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("carry"));
        h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate"));
    }
    (world, h)
}

/// Contour the -Y top edge of the plate; the ball leans to -Y with its tip at the plate top.
fn contour(world: &World, h: &mut History) {
    let part = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &part).expect("features");
    let on = |p: &[f64; 3]| (p[2] - TOP).abs() < 1e-6 && (p[1] + HALF).abs() < 1e-6;
    let edge = feature::chains(&f).into_iter().find(|c| {
        let pts = feature::chain_points(&f, c);
        pts.len() >= 2 && pts.iter().all(on)
    });
    let edge = GeoSel { entity: "part".into(), feature: FeatureSel::Chain(edge.expect("the -Y top edge").id) };
    let params = OpParams::MultiAxisContour {
        tolerance: 0.05,
        clearance_z: Height::fixed(60.0),
        retract_z: Some(Height::fixed(47.0)),
        top_z: Height::fixed(TOP),
        bottom_z: Height::fixed(TOP - 1.0),
        feed: 500.0,
        plunge_feed: 120.0,
        climb: true,
        lead_deg: 0.0,
        lag_deg: 0.0,
        max_tilt_deg: 75.0,
        shank_avoid: false,
        picks: Default::default(),
    };
    h.execute(world, CreateOperation::new(world, "Edge", "Ball", SrcRef::Selection(vec![edge]), params).expect("edge"));
    h.execute(world, GenerateOperation::new(world, "Edge").expect("edge path"));
    let leans = |m: &Move| m.kind == MoveKind::Feed && m.axis.is_some_and(|a| a[1] < -0.7) && (m.to.z - TOP).abs() < 1e-6;
    assert!(path_of(world, "Edge").0.iter().any(leans), "a cut leans to -Y with its tip at the plate top");
}

/// The moves of the operation, and the rapids that verify names for the stock.
fn path_of(world: &World, op: &str) -> (Vec<Move>, Vec<usize>) {
    let tp = model::toolpath_of(world, &model::find_by_name(world, op).expect("op")).expect("path");
    let named = tp.warnings.iter().filter_map(|w| match *w {
        Warning::RapidInStock { at } | Warning::ShankHit { at, .. } => Some(at),
        _ => None,
    });
    (tp.path.moves.clone(), named.collect())
}

fn post(world: &World) -> Result<(), String> {
    posting::post_setup_unwritten(world).map(|_| ()).map_err(|e| format!("{e:?}"))
}

/// The leaning contour, then the holes with their hop at `hop`: the error of the generation, the
/// rapids that verify names, and what the post says.
fn holes(hop: f64, carried: bool) -> (Option<String>, Vec<usize>, Result<(), String>) {
    let (world, mut h) = world_of(carried);
    contour(&world, &mut h);
    let mut params = drill(HOLE_Y, hop, HOLE_R);
    let OpParams::Drill { clearance_z, top_z, holes, .. } = &mut params else { panic!("a drill") };
    (*clearance_z, *top_z) = (Height::fixed(60.0), Height::fixed(hop.min(STOCK_TOP)));
    for (hole, x) in holes.iter_mut().zip([-12.0, 12.0]) {
        (hole.xy, hole.entry_z, hole.floor_z) = (Point2::new(x, HOLE_Y), hop.min(STOCK_TOP), 30.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Holes", "Small", SrcRef::Entity("part".into()), params).expect("holes"));
    match GenerateOperation::new(&world, "Holes") {
        Err(e) => (Some(format!("{e:?}")), vec![], post(&world)),
        Ok(cmd) => {
            h.execute(&world, cmd);
            (None, path_of(&world, "Holes").1, post(&world))
        }
    }
}

/// At the floor of the leaning cut, and in the range of the mesh error over it: the removal of a
/// leaning cut is no air for an upright operation, so it gets no path and nothing posts.
#[test]
fn an_upright_operation_with_its_hop_at_the_floor_of_a_leaning_cut_is_refused() {
    for carried in [false, true] {
        for up in [0.0, NEAR, 0.5] {
            let (refused, _, posted) = holes(TOP + up, carried);
            let why = refused.unwrap_or_default();
            assert!(why.contains("would cross uncut stock"), "carried {carried}, {up} mm over the floor: {why}");
            assert!(posted.is_err(), "carried {carried}, {up} mm over the floor: the post refuses");
        }
    }
}

/// The control, in the first setup only: in the carried setup the post holds these holes also with
/// a hop over the stock, so that setup has no control here.
#[test]
fn the_same_holes_with_their_hop_over_the_stock_post_in_the_first_setup() {
    assert_eq!(holes(47.0, false), (None, vec![], Ok(())));
}
