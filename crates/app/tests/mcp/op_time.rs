//! #6108: the estimated time of each operation. `get_job` carries
//! `est_s`, `est_cut_s` and `est_rapid_s` for a current operation, by the
//! tool list's own law, so the operations of a tool plus its per-load
//! tool-change allowance are the tool row and the setup total; a
//! never-generated or stale operation carries no key (not 0).
//! Gate map: covers app::op_time, app::tool_list (tally, rows) and
//! app::mcp::job (get_job).
//! Provenance: our own tests; no HSMWorks material involved.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use camcraft_app::mcp::Server;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tool_list::{self, TOOL_CHANGE_S};
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{json, Value};

const TOOL: &str = "EM-0400-2FL";

fn face(feed: f64) -> OpParams {
    OpParams::Face {
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        floor_stock: 0.0,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed,
        plunge_feed: feed / 4.0,
        climb: true,
        picks: Default::default(),
    }
}

/// Face1 and Face2 generated at different feeds, Face3 never generated,
/// all on one tool; saved to `path`. Returns the world it saved.
fn save_project(path: &std::path::Path) -> World {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    for (name, feed, generate) in [("Face1", 1200.0, true), ("Face2", 600.0, true), ("Face3", 1200.0, false)] {
        let op = CreateOperation::new(&world, name, TOOL, SrcRef::Stock, face(feed));
        h.execute(&world, op.expect("op"));
        if generate {
            h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
        }
    }
    project::save(&world, path).expect("save");
    world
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

fn secs(row: &Value, key: &str) -> f64 {
    row[key].as_f64().unwrap_or_else(|| panic!("{key} is a number: {row}"))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0)
}

#[test]
fn get_job_reports_each_operations_estimate_and_its_sum_is_the_tool_row() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("times.camproj");
    let world = save_project(&file);
    let mut s = Server::new();
    call(&mut s, 1, "open_project", json!({ "path": file.to_string_lossy() }));
    let job = call(&mut s, 2, "get_job", json!({}));

    let mut sum = 0.0;
    for key in ["Face1", "Face2"] {
        let row = op(&job, key);
        assert_eq!(row["status"], json!("ok"), "{row}");
        let total = secs(row, "est_s");
        assert!(total > 0.0, "{row}");
        assert!(near(secs(row, "est_cut_s") + secs(row, "est_rapid_s"), total), "cut + rapid = total: {row}");
        sum += total;
    }
    // Half the feed: the slower op takes longer.
    assert!(secs(op(&job, "Face2"), "est_s") > secs(op(&job, "Face1"), "est_s"), "{job}");
    // Not generated: no time, not 0.
    let never = op(&job, "Face3");
    assert!(never.get("est_s").is_none() && never.get("est_cut_s").is_none(), "{never}");

    // The operations plus the per-load allowance are the tool row and the setup total.
    let rows = tool_list::for_setup(&world, None);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let row_s = sum + rows[0].changes as f64 * TOOL_CHANGE_S;
    assert!(near(row_s, rows[0].minutes * 60.0), "ops {row_s} s vs tool row {} min", rows[0].minutes);
    assert!(near(row_s, tool_list::setup_minutes(&world, None) * 60.0), "setup total");
}

#[test]
fn a_stale_operation_reports_no_estimate() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("stale.camproj");
    save_project(&file);
    let mut s = Server::new();
    call(&mut s, 1, "open_project", json!({ "path": file.to_string_lossy() }));
    call(&mut s, 2, "edit_operation", json!({ "name": "Face1", "params": { "stepover": 2.0 } }));
    let job = call(&mut s, 3, "get_job", json!({}));
    let stale = op(&job, "Face1");
    assert_eq!(stale["status"], json!("stale"), "{stale}");
    assert!(stale.get("est_s").is_none() && stale.get("est_rapid_s").is_none(), "{stale}");
    let fine = op(&job, "Face2");
    assert_eq!(fine["status"], json!("ok"), "{fine}");
    assert!(secs(fine, "est_s") > 0.0, "{fine}");
}

// #7222: the cutting time per operation and the program totals, a sibling
// file of this group (it keeps the full `mcp.rs` module list from growing).
#[path = "op_time_7222.rs"]
mod op_time_7222;
