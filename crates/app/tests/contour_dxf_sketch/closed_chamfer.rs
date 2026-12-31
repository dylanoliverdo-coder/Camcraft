//! Closed DXF chamfer command, MCP and post pins (#4649).
//! Gate map: covers app::mcp, app::sketch_model, app::operation (generate,
//! contour_sketch_pick, chamfer_sketch), app::project, app::posting.
//! Provenance: synthetic ASCII DXF fixtures and public cone geometry.

use super::*;
use camcraft_app::mcp::Server;

#[path = "closed_chamfer_cases.rs"]
mod cases;

#[path = "closed_chamfer_placement.rs"]
mod placement;

const CHAMFER_TOOL: &str = "CM-0600-90";

fn rectangle_dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\nrim\n90\n4\n70\n1\n10\n-20\n20\n-15\n10\n20\n20\n-15\n\
     10\n20\n20\n15\n10\n-20\n20\n15\n0\nENDSEC\n0\nEOF\n"
}

fn chamfer_params() -> OpParams {
    let mut params = operation::seed_params(OpType::Chamfer2D.ordinal());
    if let OpParams::Chamfer2D { width, clearance_z, top_z, tolerance, .. } = &mut params {
        *width = 0.5;
        *clearance_z = Height::fixed(20.0);
        *top_z = Height::fixed(10.0);
        *tolerance = 0.01;
    }
    params
}

fn mcp_call(server: &mut Server, name: &str, args: Value) -> (bool, Value) {
    let reply = server.handle(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": name, "arguments": args }
    })).expect("MCP reply");
    let result = &reply["result"];
    let error = result["isError"] == json!(true);
    let body = if error { result["content"][0]["text"].clone() }
        else { result["structuredContent"].clone() };
    (error, body)
}

fn mcp_ok(server: &mut Server, name: &str, args: Value) -> Value {
    let (error, body) = mcp_call(server, name, args);
    assert!(!error, "{name} refused: {body}");
    body
}

fn mcp_fixture(tag: &str) -> (PathBuf, Server, String) {
    let dir = tmp_dir(tag);
    let path = write_dxf(&dir, "rim.dxf", rectangle_dxf());
    let mut server = Server::new();
    server.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18" } })).expect("initialize");
    mcp_ok(&mut server, "set_stock", json!({ "box": { "dx": 60.0, "dy": 50.0, "dz": 10.0 } }));
    mcp_ok(&mut server, "add_tool", json!({ "catalog": CHAMFER_TOOL }));
    mcp_ok(&mut server, "import_dxf", json!({ "path": path.to_string_lossy() }));
    let features = mcp_ok(&mut server, "list_features", json!({ "model": "rim" }));
    let chain = features["chains"][0]["id"].as_str().expect("closed chain id").to_owned();
    mcp_ok(&mut server, "add_operation", json!({
        "kind": "2D Chamfer", "tool": CHAMFER_TOOL, "name": "Break",
        "params": &project::params_to_json(&chamfer_params())["chamfer2_d"]
    }));
    (dir, server, chain)
}

#[test]
fn mcp_picked_closed_chain_chamfer_generates() {
    let (dir, mut server, chain) = mcp_fixture("closed-chamfer-mcp-chain");
    mcp_ok(&mut server, "set_operation_geometry", json!({
        "operation": "Break", "picks": [{ "model": "rim", "id": chain }]
    }));
    mcp_ok(&mut server, "generate", json!({ "name": "Break" }));
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn mcp_refuses_a_chamfer_point_on_known_sketch_geometry_at_edit() {
    let (dir, mut server, chain) = mcp_fixture("closed-chamfer-mcp-seam-refusal");
    mcp_ok(&mut server, "set_operation_geometry", json!({
        "operation": "Break", "picks": [{ "model": "rim", "id": chain }]
    }));
    let (err, body) = mcp_call(&mut server, "edit_operation", json!({
        "name": "Break", "params": { "picks": { "exit": [[0.0, 15.0]] } }
    }));
    std::fs::remove_dir_all(dir).expect("remove fixture");
    let why = body.to_string();
    assert!(err && why.contains("2D Chamfer") && why.contains("closed model boundaries"), "{why}");
}
