//! #4480: a failed generation is visible through MCP. A project file that
//! carries the `failure` record opens as `"status": "failed"` in `get_job`,
//! with the reason (`failure.message`) and the spot (`failure.at`); an
//! input edit ends it (stale, no `failure` key); an operation that never
//! failed has no `failure` key. The operation rows of `open_project` and of
//! a script's `cam.operations()` carry the same key (review F3).
//! Provenance: our own MCP contract and design note of #4480.
//! Gate map: covers app::mcp::job (get_job, op_full), app::script::api
//! (st_str, op_view, failure_view), app::mcp::tools (open_project),
//! app::script (cam.operations), app::project (failure).

use camcraft_app::commands::{
    AddTool, CommandError, CreateOperation, GenerateOperation, History, RecordGenerationFailure, SetStock,
};
use camcraft_app::geometry::Point3;
use camcraft_app::mcp::Server;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use serde_json::{json, Value};

const WHY: &str = "Face1: the test refuses it";

fn face() -> OpParams {
    OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

/// Save a project whose Face1 was generated, then refused (and Face2, which
/// never failed), to `path`.
fn save_failed_project(path: &std::path::Path) {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    for name in ["Face1", "Face2"] {
        let op = CreateOperation::new(&world, name, "EM-0400-2FL", SrcRef::Stock, face());
        h.execute(&world, op.expect("op"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    let err = CommandError::MachiningAt { msg: WHY.into(), at: Point3::new(1.0, 2.0, 3.0) };
    h.execute(&world, RecordGenerationFailure::new(&world, "Face1", &err).expect("record"));
    project::save(&world, path).expect("save");
}

fn call(server: &mut Server, id: i64, name: &str, args: Value) -> Value {
    let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = server.handle(&msg).expect("request answered");
    let result = &reply["result"];
    assert!(result.is_object(), "{reply}");
    assert_ne!(result["isError"], json!(true), "{name}: {result}");
    result["structuredContent"].clone()
}

fn op<'a>(job: &'a Value, key: &str) -> &'a Value {
    job["operations"].as_array().expect("operations").iter().find(|o| o["key"] == key).expect("the operation")
}

#[test]
fn get_job_reports_failed_with_the_reason_and_the_project_key_round_trips() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("failed.camproj");
    save_failed_project(&file);
    assert!(std::fs::read_to_string(&file).expect("read").contains("\"failure\""), "the record is in the file");

    let mut s = Server::new();
    call(&mut s, 1, "open_project", json!({ "path": file.to_string_lossy() }));
    let job = call(&mut s, 2, "get_job", json!({}));
    let failed = op(&job, "Face1");
    assert_eq!(failed["status"], json!("failed"), "{failed}");
    assert_eq!(failed["failure"]["message"], json!(WHY), "{failed}");
    assert_eq!(failed["failure"]["at"], json!([1.0, 2.0, 3.0]), "{failed}");
    // An operation that never failed: its own status, and no `failure` key.
    let fine = op(&job, "Face2");
    assert_eq!(fine["status"], json!("ok"), "{fine}");
    assert!(fine.get("failure").is_none(), "{fine}");

    // The record survives the MCP save: the same key comes back out.
    let copy = dir.path().join("copy.camproj");
    call(&mut s, 3, "save_project", json!({ "path": copy.to_string_lossy() }));
    assert!(std::fs::read_to_string(&copy).expect("read").contains("\"failure\""));
}

#[test]
fn an_input_edit_through_mcp_ends_the_failed_status_and_the_key() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("failed.camproj");
    save_failed_project(&file);
    let mut s = Server::new();
    call(&mut s, 1, "open_project", json!({ "path": file.to_string_lossy() }));
    call(&mut s, 2, "edit_operation", json!({ "name": "Face1", "params": { "stepover": 2.0 } }));
    let job = call(&mut s, 3, "get_job", json!({}));
    let edited = op(&job, "Face1");
    assert_eq!(edited["status"], json!("stale"), "{edited}");
    assert!(edited.get("failure").is_none(), "{edited}");
}

/// The row of `key` in an operation list.
fn row<'a>(rows: &'a Value, key: &str) -> &'a Value {
    rows.as_array().expect("rows").iter().find(|o| o["key"] == key).expect("the operation row")
}

fn assert_failure_rows(rows: &Value, from: &str) {
    let failed = row(rows, "Face1");
    assert_eq!(failed["status"], json!("failed"), "{from}: {failed}");
    assert_eq!(failed["failure"]["message"], json!(WHY), "{from}: {failed}");
    // A script's numbers come back as JSON numbers of either form.
    let at: Vec<f64> = failed["failure"]["at"].as_array().map_or(Vec::new(), |a| a.iter().filter_map(Value::as_f64).collect());
    assert_eq!(at, vec![1.0, 2.0, 3.0], "{from}: {failed}");
    let fine = row(rows, "Face2");
    assert_eq!(fine["status"], json!("ok"), "{from}: {fine}");
    assert!(fine.get("failure").is_none(), "{from}: {fine}");
}

#[test]
fn open_project_and_script_rows_carry_the_reason_and_the_spot() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("failed.camproj");
    save_failed_project(&file);
    let mut s = Server::new();
    let opened = call(&mut s, 1, "open_project", json!({ "path": file.to_string_lossy() }));
    assert_failure_rows(&opened["operations"], "open_project");
    let path = json!(file.display().to_string()).to_string();
    let out = camcraft_app::script::run(&format!("cam.load({path}); cam.operations()"));
    assert!(out.ok, "{:?}", out.errors);
    assert_failure_rows(&out.result, "cam.operations()");
}

#[test]
fn get_job_updates_first_traverse_warning_count_after_fixture_move() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("fixture_warn.camproj");

    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    let mut p = face();
    if let OpParams::Face { clearance_z, cut_z, .. } = &mut p {
        *clearance_z = Height::fixed(25.0);
        *cut_z = Height::fixed(9.0);
    }
    h.execute(&world, CreateOperation::new(&world, "Face1", "EM-0400-2FL", SrcRef::Stock, p).expect("op"));
    h.execute(&world, GenerateOperation::new(&world, "Face1").expect("generate"));
    let clamp = camcraft_app::model::spawn(&world, "Clamp1");
    let facets = camcraft_app::geometry::cube(Point3::new(150.0, 150.0, 0.0), Point3::new(160.0, 160.0, 40.0)).facets.to_vec();
    camcraft_app::model::set_facets(&world, &clamp, facets.into());
    camcraft_app::model::set_rev(&world, &clamp, 1);
    h.execute(&world, camcraft_app::commands::TagFixture::new(&world, "Clamp1", None).expect("tag"));
    project::save(&world, &file).expect("save");

    let mut s = Server::new();
    call(&mut s, 1, "open_project", json!({ "path": file.to_string_lossy() }));
    let job = call(&mut s, 2, "get_job", json!({}));
    assert_eq!(op(&job, "Face1")["warnings"], json!(1), "{job}");
}
