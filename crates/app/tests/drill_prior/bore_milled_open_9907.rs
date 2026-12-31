//! #9907: a hole drilled with a smaller starter drill and then milled to
//! size with a flat end mill must generate for a tap or counterbore pilot
//! in every stock size (40 mm and 400 mm), while shallow, narrow, absent,
//! or non-flat mill passes stay refused.
//!
//! Provenance: synthetic plate and box fixture modeled on `pilot_stock_margin.rs`.
//! No vendor material consulted.

use serde_json::json;

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::machining2d::{BoreStrategy, PassStart};
use camcraft_app::model;
use camcraft_app::operation::{Height, OpParams, OpStatus, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::common::solid_part::{cap, circle, rect, walls};

fn tool(base: &str, patch: serde_json::Value) -> camcraft_app::tools::Tool {
    let t = catalog()
        .into_iter()
        .find(|(n, _)| *n == base)
        .map(|(_, t)| t)
        .expect("catalog");
    let mut d = camcraft_app::project::tool_to_json(&t);
    if let (serde_json::Value::Object(o), serde_json::Value::Object(p)) = (&mut d, patch) {
        o.extend(p);
    }
    camcraft_app::project::tool_from_json(&d).expect("tool json")
}

/// Synthetic 40 mm plate, z 0..10, with a through hole of `hole_radius`.
/// The stock box stays solid, so raw stock never opens the bore check.
fn plate(hole_radius: f64) -> Vec<Triangle> {
    let (outer, hole) = (rect(-20.0, -20.0, 20.0, 20.0), circle((0.0, 0.0), hole_radius, 48));
    let mut f = Vec::new();
    walls(&outer, 0.0, 10.0, true, &mut f);
    cap(&outer, Some(&hole), 10.0, true, &mut f);
    walls(&hole, 0.0, 10.0, false, &mut f);
    cap(&outer, Some(&hole), 0.0, false, &mut f);
    f
}

fn hole(radius: f64, floor_z: f64) -> Hole {
    Hole {
        xy: Point2::new(0.0, 0.0),
        radius,
        entry_z: 10.0,
        floor_z,
        through: floor_z <= 0.0,
        stepped: false,
    }
}

fn drill_params(radius: f64) -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole(radius, 0.0)],
        cross: Vec::new(),
        picks: Default::default(),
        deep_peck: None,
    }
}

fn mill_bore_params(radius: f64, floor_z: f64) -> OpParams {
    OpParams::Bore {
        break_through: None,
        strategy: BoreStrategy::Helical { spring_pass: false },
        pass_start: PassStart::Auto,
        links: camcraft_app::links::Links::PLANAR,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(10.0),
        bottom_z: Some(Height::fixed(floor_z)),
        stock_to_leave: 0.0,
        stepdown: 0.5,
        feed: 400.0,
        plunge_feed: 150.0,
        climb: true,
        tolerance: 0.01,
        holes: vec![hole(radius, floor_z)],
        picks: Default::default(),
        entry: Default::default(),
    }
}

fn tap_params() -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: Some(Height::fixed(4.0)),
        cycle: CycleChoice::Tap,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole(2.5, 0.0)],
        cross: Vec::new(),
        picks: Default::default(),
        deep_peck: None,
    }
}

fn counterbore_params() -> OpParams {
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: Some(Height::fixed(6.0)),
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 200.0,
        plunge_feed: 100.0,
        holes: vec![hole(4.0, 0.0)],
        cross: Vec::new(),
        picks: Default::default(),
        deep_peck: None,
    }
}

fn run_op(
    world: &flecs_ecs::prelude::World,
    h: &mut History,
    name: &str,
    tool_name: &str,
    src: SrcRef,
    params: OpParams,
) -> Result<(), String> {
    h.execute(
        world,
        CreateOperation::new(world, name, tool_name, src, params).map_err(|e| e.to_string())?,
    );
    h.execute(world, GenerateOperation::new(world, name).map_err(|e| e.to_string())?);
    let e = model::find_by_name(world, name).expect("op");
    match camcraft_app::operation::status_of(world, &e) {
        OpStatus::Ok => Ok(()),
        other => Err(format!("{other:?}: {:?}", camcraft_app::operation::failure_of(world, &e))),
    }
}

struct MillStep {
    tool_patch: serde_json::Value,
    radius: f64,
    floor_z: f64,
}

fn try_tap_with_mill(side: f64, starter_dia: f64, mill: Option<MillStep>) -> String {
    let world = camcraft_app::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(plate(2.5))));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::Box { dx: side, dy: side, dz: 10.0 }, Default::default())
            .expect("stock"),
    );
    let starter = tool("DR-0600", json!({ "diameter": starter_dia, "shank_d": starter_dia }));
    let tap = tool("TAP-M6", json!({}));
    h.execute(&world, AddTool::new(&world, "DRILL", starter).expect("starter"));
    h.execute(&world, AddTool::new(&world, "TAP", tap).expect("tap"));
    if let Err(e) = run_op(&world, &mut h, "STARTER", "DRILL", SrcRef::Entity("plate".into()), drill_params(starter_dia * 0.5)) {
        return format!("starter: {e}");
    }
    if let Some(ms) = mill {
        let end_mill = tool("EM-0400-2FL", ms.tool_patch);
        h.execute(&world, AddTool::new(&world, "MILL", end_mill).expect("mill"));
        if let Err(e) = run_op(&world, &mut h, "OPEN_BORE", "MILL", SrcRef::Stock, mill_bore_params(ms.radius, ms.floor_z)) {
            return format!("mill: {e}");
        }
    }
    run_op(&world, &mut h, "THREAD", "TAP", SrcRef::Entity("plate".into()), tap_params())
        .err()
        .unwrap_or_default()
}

#[test]
fn m6_tap_posts_after_small_drill_and_flat_end_mill_in_40_mm_and_400_mm_stock() {
    let flat_d3 = || json!({ "diameter": 3.0, "shank_d": 3.0 });
    let bull_d3 = || json!({ "kind": "bull_nose", "diameter": 3.0, "shank_d": 3.0, "corner_r": 0.5 });

    for side in [40.0, 400.0] {
        // Small starter drill (D3.0 < M6 minor 4.917 mm) + flat end mill to D5.0 down to z=2.0 -> posts.
        let ok = try_tap_with_mill(side, 3.0, Some(MillStep { tool_patch: flat_d3(), radius: 2.5, floor_z: 2.0 }));
        assert!(ok.is_empty(), "stock {side} mm: drilled small + milled to size must post, got: {ok}");

        // Without the mill, the D3.0 starter is refused in both stock sizes (#7454).
        let no_mill = try_tap_with_mill(side, 3.0, None);
        assert!(no_mill.contains("not drilled yet"), "stock {side} mm: starter alone must refuse, got: {no_mill}");

        // Flat end mill stopping too shallow (z=5.5 > tap low z=4.0) stays refused.
        let shallow = try_tap_with_mill(side, 3.0, Some(MillStep { tool_patch: flat_d3(), radius: 2.5, floor_z: 5.5 }));
        assert!(shallow.contains("not drilled yet"), "stock {side} mm: shallow mill must refuse, got: {shallow}");

        // Flat end mill opening too narrow (D4.3 < M6 minor - 0.2) stays refused.
        let narrow = try_tap_with_mill(side, 3.0, Some(MillStep { tool_patch: flat_d3(), radius: 2.15, floor_z: 2.0 }));
        assert!(narrow.contains("not drilled yet"), "stock {side} mm: narrow mill must refuse, got: {narrow}");

        // Bull-nose end mill (corner_r > 0) does not prove the bore open.
        let bull = try_tap_with_mill(side, 3.0, Some(MillStep { tool_patch: bull_d3(), radius: 2.5, floor_z: 2.0 }));
        assert!(bull.contains("not drilled yet"), "stock {side} mm: bull nose must refuse, got: {bull}");
    }
}

#[test]
fn counterbore_pilot_posts_after_small_drill_and_flat_end_mill() {
    for side in [40.0, 400.0] {
        let world = camcraft_app::world::new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("plate", Mesh::from_facets(plate(4.0))));
        h.execute(
            &world,
            SetStock::new(&world, StockShape::Box { dx: side, dy: side, dz: 10.0 }, Default::default())
                .expect("stock"),
        );
        let starter = tool("DR-0600", json!({ "diameter": 2.0, "shank_d": 2.0 }));
        let end_mill = tool("EM-0400-2FL", json!({ "diameter": 2.0, "shank_d": 2.0 }));
        let cbore = tool(
            "EM-1000-4FL",
            json!({ "kind": "counterbore", "diameter": 8.0, "tip_diameter": 3.0, "width": 3.0, "shank_d": 8.0 }),
        );
        h.execute(&world, AddTool::new(&world, "DRILL", starter).expect("starter"));
        h.execute(&world, AddTool::new(&world, "MILL", end_mill).expect("mill"));
        h.execute(&world, AddTool::new(&world, "CB", cbore).expect("cbore"));

        run_op(&world, &mut h, "STARTER", "DRILL", SrcRef::Entity("plate".into()), drill_params(1.0))
            .expect("starter generates");
        run_op(&world, &mut h, "OPEN_BORE", "MILL", SrcRef::Stock, mill_bore_params(1.6, 2.0))
            .expect("mill bore generates");
        let res = run_op(&world, &mut h, "CBORE", "CB", SrcRef::Entity("plate".into()), counterbore_params());
        assert!(res.is_ok(), "stock {side} mm: counterbore pilot after small drill + flat end mill must post, got: {res:?}");
    }
}
