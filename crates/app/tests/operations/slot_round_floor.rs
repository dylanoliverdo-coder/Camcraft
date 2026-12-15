//! #4741: a Slot takes a ball end mill when its floor is round (a stated
//! floor radius). A made-up slot R3 x 5 deep with a 6 mm ball: the path
//! is the centre line and the tip stands on the floor's lowest point. A
//! flat floor with a ball, a round floor with a flat tool and a floor
//! radius smaller than the ball radius are refused by name - when the
//! operation is made or re-tooled, and again at generation. The floor
//! radius is in the project file only when it is set.
//!
//! Provenance: machine-tool handbook practice (a radius groove is cut
//! with a ball end mill on its centre line) and plane geometry, read
//! against our own command model; no vendor material consulted.
//!
//! Gate map (M4.4): covers app::operation::slot_floor, app::operation
//! (generate, tool_law), app::commands (CreateOperation,
//! EditOperationLinks, EditOperationParams, ChangeTool), app::project.
//! Lane shape (M4.4): all tests here run in milliseconds.

use flecs_ecs::prelude::World;

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, ChangeTool, CommandError, CreateOperation, EditOperationLinks, EditOperationParams, GenerateOperation, History, SetStock,
};
use camcraft_app::geo2d::Point2;
use camcraft_app::mcp::Server;
use camcraft_app::{model, project};
use camcraft_app::operation::{self, tool_gate, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, Tool, ToolKind};
use camcraft_app::world::new_world;
use serde_json::{Value, json};

const BALL: &str = "BN-0600";
const FLAT: &str = "EM-0600-4FL";

fn stocked(name: &str) -> Tool {
    catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool")
}

/// Box stock 80 x 40 x 20 (top at Z20), the 6 mm ball and the 6 mm end mill.
fn world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let stock = StockShape::Box { dx: 80.0, dy: 40.0, dz: 20.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    h.execute(&world, AddTool::new(&world, BALL, stocked(BALL)).expect("ball"));
    h.execute(&world, AddTool::new(&world, FLAT, stocked(FLAT)).expect("end mill"));
    (world, h)
}

/// A typed slot from (-10, 0) to (10, 0), 5 mm deep from the stock top.
fn slot(width: f64, radius: f64) -> OpParams {
    let mut params = operation::seed_params(OpType::Slot.ordinal());
    let OpParams::Slot { a, b, width: w, floor_radius, clearance_z, top_z, bottom_z, stepdown, stepover, .. } = &mut params else {
        panic!("the Slot seed is a Slot");
    };
    (*a, *b) = (Point2::new(-10.0, 0.0), Point2::new(10.0, 0.0));
    (*w, *floor_radius) = (width, radius);
    *clearance_z = Height::fixed(30.0);
    *top_z = Height::fixed(20.0);
    *bottom_z = Height::fixed(15.0);
    (*stepdown, *stepover) = (2.0, 1.0);
    params
}

fn refused<T>(r: Result<T, CommandError>, what: &str) -> String {
    match r {
        Ok(_) => panic!("{what} must be refused"),
        Err(e) => e.to_string(),
    }
}

const FLAT_FLOOR: &str = "'BN-0600' is a ball-nose and the slot has a flat floor: a ball leaves the floor corners uncut";

#[test]
fn a_ball_cuts_an_r3_slot_5_deep_on_its_centre_line() {
    let (world, mut h) = world();
    h.execute(&world, CreateOperation::new(&world, "S1", BALL, SrcRef::Stock, slot(6.0, 3.0)).expect("a ball in a round-bottom slot"));
    h.execute(&world, GenerateOperation::new(&world, "S1").expect("generate"));
    let e = model::find_by_name(&world, "S1").expect("op");
    let path = model::toolpath_of(&world, &e).expect("cached path").path;
    let cuts: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.x != m.to.x).collect();
    assert!(!cuts.is_empty());
    for m in &cuts {
        assert_eq!((m.from.y, m.to.y), (0.0, 0.0), "on the centre line: {m:?}");
        assert!(m.from.x.abs() <= 10.0 && m.to.x.abs() <= 10.0, "between the ends: {m:?}");
    }
    // By hand: top Z20, 5 deep - the tip at Z15, the ball centre at Z18.
    let deepest = path.moves.iter().map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert_eq!(deepest, 15.0);
    assert_eq!(deepest + stocked(BALL).diameter * 0.5, 18.0);
}

#[test]
fn a_floor_wider_than_the_ball_is_cut_in_rows_at_the_stepover() {
    // Width 10, floor R5, ball R3: rows at y = -2..2 by 1 (see the motion pins).
    let (world, mut h) = world();
    h.execute(&world, CreateOperation::new(&world, "S1", BALL, SrcRef::Stock, slot(10.0, 5.0)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "S1").expect("generate"));
    let e = model::find_by_name(&world, "S1").expect("op");
    let path = model::toolpath_of(&world, &e).expect("cached path").path;
    let mut ys: Vec<f64> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.x != m.to.x).map(|m| m.from.y).collect();
    ys.sort_by(f64::total_cmp);
    ys.dedup();
    assert_eq!(ys, [-2.0, -1.0, 0.0, 1.0, 2.0]);
    let deepest_at = |y: f64| path.moves.iter().filter(|m| m.from.y == y && m.to.y == y).map(|m| m.to.z).fold(f64::INFINITY, f64::min);
    assert_eq!(deepest_at(0.0), 15.0);
    assert!((deepest_at(2.0) - 17.0).abs() < 1e-12 && (deepest_at(-2.0) - 17.0).abs() < 1e-12);
}

#[test]
fn a_ball_on_a_flat_floor_slot_is_refused_at_create_and_at_set_tool() {
    let (world, mut h) = world();
    let msg = refused(CreateOperation::new(&world, "S1", BALL, SrcRef::Stock, slot(6.0, 0.0)), "a ball on a flat floor");
    assert!(msg.contains(FLAT_FLOOR), "{msg}");
    assert!(model::find_by_name(&world, "S1").is_none());
    h.execute(&world, CreateOperation::new(&world, "S1", FLAT, SrcRef::Stock, slot(6.0, 0.0)).expect("the end mill cuts the flat floor"));
    let msg = refused(EditOperationLinks::new(&world, "S1", Some(BALL), None), "re-tool to a ball");
    assert!(msg.contains(FLAT_FLOOR), "{msg}");
    // The floor radius cannot be set while the end mill is mounted.
    let msg = refused(EditOperationParams::new(&world, "S1", slot(6.0, 3.0)), "a round floor with an end mill");
    assert!(msg.contains("'EM-0600-4FL' is a flat end mill and the slot has a round floor (floor radius 3.000 mm)"), "{msg}");
}

#[test]
fn a_floor_radius_smaller_than_the_ball_radius_is_refused_by_name() {
    let (world, _h) = world();
    let msg = refused(CreateOperation::new(&world, "S1", BALL, SrcRef::Stock, slot(4.0, 2.0)), "R2 floor, R3 ball");
    assert!(msg.contains("'BN-0600': the slot's floor radius is 2.000 mm and the ball radius is 3.000 mm"), "{msg}");
    let msg = refused(CreateOperation::new(&world, "S2", BALL, SrcRef::Stock, slot(10.0, 3.0)), "R3 floor, 10 wide");
    assert!(msg.contains("the slot's floor radius is 3.000 mm and the slot is 10.000 mm wide"), "{msg}");
}

#[test]
fn a_tool_retyped_to_a_ball_under_a_flat_slot_is_refused_at_generation() {
    // The kind family now holds the ball, so the retype is accepted; the
    // floor law at generation is the door that never lets the path out.
    let (world, mut h) = world();
    h.execute(&world, CreateOperation::new(&world, "S1", FLAT, SrcRef::Stock, slot(6.0, 0.0)).expect("create"));
    if let Ok(cmd) = ChangeTool::new(&world, FLAT, stocked(BALL)) {
        h.execute(&world, cmd);
        let now = model::find_by_name(&world, FLAT).and_then(|e| model::tool_of(&world, &e)).expect("tool");
        assert_eq!(now.kind, ToolKind::BallNose);
        let err = GenerateOperation::new(&world, "S1").map(|_| ()).expect_err("a ball on a flat floor").to_string();
        assert!(err.contains("is a ball-nose and the slot has a flat floor"), "{err}");
    } else {
        panic!("the retype to a ball is a legal tool edit");
    }
}

#[test]
fn the_slot_family_names_the_ball_and_every_other_flat_kind_still_refuses_it() {
    let (world, _h) = world();
    assert!(tool_gate::tool_refusal(&world, OpType::Slot.info(), BALL, false).is_none());
    let why = tool_gate::tool_refusal(&world, OpType::Pocket.info(), BALL, false).expect("a 2D Pocket floor is flat");
    assert!(why.contains("'BN-0600' is a ball-nose; a 2D Pocket operation cuts with a flat end mill or bull-nose"), "{why}");
}

#[test]
fn a_new_slot_is_offered_a_flat_tool_before_a_ball() {
    // The quick-add mounts the last fitting tool on a flat-floor seed: a
    // ball whose name sorts last must not be that pick.
    let (world, mut h) = world();
    h.execute(&world, AddTool::new(&world, "ZZ-BALL", stocked(BALL)).expect("a ball that sorts last"));
    let fit = tool_gate::fitting_tools(&world, OpType::Slot.info());
    assert_eq!(fit, ["BN-0600", "ZZ-BALL", "EM-0600-4FL"]);
    let pick = fit.last().expect("a tool");
    h.execute(&world, CreateOperation::new(&world, "S1", pick, SrcRef::Stock, slot(6.0, 0.0)).expect("a flat slot with the pick"));
}

#[test]
fn the_floor_radius_is_in_the_project_file_only_when_it_is_set() {
    let (world, mut h) = world();
    h.execute(&world, CreateOperation::new(&world, "S1", FLAT, SrcRef::Stock, slot(6.0, 0.0)).expect("flat"));
    let text = project::save_text(&world).expect("save");
    assert!(!text.contains("floor_radius"), "no key for a flat floor");
    h.execute(&world, CreateOperation::new(&world, "S2", BALL, SrcRef::Stock, slot(6.0, 3.0)).expect("round"));
    let path = std::env::temp_dir().join(format!("camcraft-slot-round-{}.camproj", std::process::id()));
    project::save(&world, &path).expect("save");
    let back = new_world();
    project::load(&back, &path).expect("load");
    let _ = std::fs::remove_file(&path);
    let read = model::find_by_name(&back, "S2").and_then(|e| model::operation_of(&back, &e)).expect("S2").params;
    assert_eq!(read, slot(6.0, 3.0));
    // A round floor is a different operation to the cache; a flat one keeps its stamp.
    let stamp = |p: OpParams| operation::current_stamp(&world, BALL, &SrcRef::Stock, &p, "X", None);
    assert_ne!(stamp(slot(6.0, 3.0)), stamp(slot(6.0, 0.0)));
}

fn mcp(s: &mut Server, name: &str, args: Value) -> (bool, Value) {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = s.handle(&msg).expect("an answer");
    let r = reply["result"].clone();
    (r["isError"] == json!(true), r)
}

#[test]
fn mcp_makes_a_round_bottom_slot_and_hears_the_refusal() {
    let mut s = Server::new();
    assert!(!mcp(&mut s, "set_stock", json!({ "box": { "dx": 80.0, "dy": 40.0, "dz": 20.0 } })).0);
    assert!(!mcp(&mut s, "add_tool", json!({ "catalog": BALL })).0);
    // The seed is a flat floor: a ball is refused by name.
    let (err, r) = mcp(&mut s, "add_operation", json!({ "kind": "Slot", "tool": BALL, "name": "S" }));
    assert!(err && r.to_string().contains("is a ball-nose and the slot has a flat floor"), "{r}");
    let round = json!({ "kind": "Slot", "tool": BALL, "name": "S", "params": { "width": 6.0, "floor_radius": 3.0 } });
    let (err, r) = mcp(&mut s, "add_operation", round);
    assert!(!err, "{r}");
    let (err, r) = mcp(&mut s, "edit_operation", json!({ "name": "S", "params": { "floor_radius": 2.0 } }));
    assert!(err && r.to_string().contains("floor radius is 2.000 mm and the ball radius is 3.000 mm"), "{r}");
    let (err, r) = mcp(&mut s, "edit_operation", json!({ "name": "S", "params": { "floor_radius": -1.0 } }));
    assert!(err, "a negative floor radius is refused: {r}");
}
