//! The MCP built-in vise tools (#788), driven in-process over the
//! server's JSON-RPC handler: a 6 in vise fitted to the stock, its jaws
//! re-opened and resized, every step one undo, every bad input a named
//! tool error.
//!
//! #6123: the default 3D ops in a vise read "unsafe", never "ok".
//!
//! Gate map (M4.4): covers app::mcp::vise_tools, app::operation::post_hold;
//! #7025 app::mcp::fixture_tools and app::fixture_struck (the housing gaps
//! of get_fixture_findings); #9363 app::mcp::align_tools
//! (place_setup_origin beside a vise).

use camcraft_app::mcp::Server;

// #7025: the spindle housing check that get_fixture_findings did not run.
#[path = "mcp_vise/housing_scope.rs"]
mod housing_scope;

use serde_json::{Value, json};

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn new() -> Self {
        let mut c = Self { server: Server::new(), next: 1 };
        c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
        c
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.server.handle(&msg).expect("a request gets a response")
    }

    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let reply = self.request("tools/call", json!({ "name": name, "arguments": args }));
        let result = &reply["result"];
        assert!(result.is_object(), "tools/call answers with a result: {reply}");
        let is_err = result["isError"] == json!(true);
        let body = if is_err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() };
        (is_err, body)
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }

    fn refused(&mut self, name: &str, args: Value) -> String {
        let (err, body) = self.call(name, args);
        assert!(err, "{name} should have refused, got {body}");
        body.as_str().unwrap_or_default().to_owned()
    }
}

fn fixtures(c: &mut Client) -> Vec<String> {
    let f = c.ok("get_fixture_findings", json!({}));
    f.to_string().match_indices("Vise 6 in").map(|(_, s)| s.to_owned()).collect()
}

#[test]
fn a_vise_is_fitted_reopened_and_undone_over_mcp() {
    let mut c = Client::new();
    let names: Vec<String> = c.request("tools/list", json!({}))["result"]["tools"]
        .as_array()
        .map(|t| t.iter().filter_map(|t| t["name"].as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    for want in ["add_builtin_vise", "set_vise"] {
        assert!(names.iter().any(|n| n == want), "missing tool {want}");
    }

    let why = c.refused("add_builtin_vise", json!({ "size": "7 in" }));
    assert!(why.contains("no built-in vise '7 in'") && why.contains("6 in"), "{why}");
    let why = c.refused("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true }));
    assert!(why.contains("no stock"), "{why}");

    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 50.0, "dz": 20.0 } }));
    let placed = c.ok("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true }));
    assert_eq!(placed["fixture"], json!("Vise 6 in"), "{placed}");
    assert_eq!(placed["vise"]["opening"], json!(50.0), "{placed}");
    assert_eq!(placed["origin"], json!([0.0, 25.0, 0.0]), "{placed}");
    assert!(!fixtures(&mut c).is_empty(), "the verifier sees it");

    let why = c.refused("set_vise", json!({ "name": "Vise 6 in", "opening": 500.0 }));
    assert!(why.contains("over the max opening"), "{why}");
    let why = c.refused("set_vise", json!({ "name": "Vise 6 in", "dimensions": { "jaw_height": 0.0 } }));
    assert!(why.contains("jaw height"), "{why}");
    let why = c.refused("set_vise", json!({ "name": "Vise 6 in", "dimensions": { "throat": 3.0 } }));
    assert!(why.contains("unknown vise dimension"), "{why}");

    let set = c.ok("set_vise", json!({ "name": "Vise 6 in", "opening": 120.0, "dimensions": { "jaw_height": 50.0 } }));
    assert_eq!(set["vise"]["opening"], json!(120.0), "{set}");
    assert_eq!(set["vise"]["jaw_height"], json!(50.0), "{set}");
    let set = c.ok("set_vise", json!({ "name": "Vise 6 in", "from_stock": true }));
    assert_eq!(set["vise"]["opening"], json!(50.0), "back against the stock: {set}");

    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    assert!(fixtures(&mut c).is_empty(), "three undos: the two edits, then the vise");
}

/// A 40 x 40 x 15 block from Z0 as an ASCII STL (a public test part).
fn write_block_stl(path: &std::path::Path) {
    let v = |i: usize| [if i & 1 == 0 { -20.0 } else { 20.0 }, if i & 2 == 0 { -20.0 } else { 20.0 }, if i & 4 == 0 { 0.0 } else { 15.0 }];
    let mut s = String::from("solid block\n");
    for q in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str(" facet normal 0 0 0\n  outer loop\n");
            for p in tri.map(v) {
                s.push_str(&format!("   vertex {} {} {}\n", p[0], p[1], p[2]));
            }
            s.push_str("  endloop\n endfacet\n");
        }
    }
    s.push_str("endsolid block\n");
    std::fs::write(path, s).expect("write stl");
}

fn rows(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}

/// #6123: a default 3D Pocket and 3D Finish of a block in a fitted 6 in
/// vise lay moves that their own checks refuse. No operation then reports
/// "ok": `generate`, `verify` and `get_job` say "unsafe" and count the
/// warnings, and verify names it under `held_by`.
#[test]
fn an_operation_its_own_checks_refuse_in_a_vise_never_reports_ok() {
    let dir = std::env::temp_dir().join(format!("camcraft-mcp-unsafe-not-ok-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let stl = dir.join("block.stl");
    write_block_stl(&stl);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl }));
    c.ok("set_stock", json!({ "box": { "dx": 50.0, "dy": 50.0, "dz": 20.0 } }));
    c.ok("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true }));
    c.ok("add_tool", json!({ "catalog": "EM-1000-4FL" }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    c.ok("add_operation", json!({ "kind": "3D Pocket", "tool": "EM-1000-4FL", "source": "block", "name": "Rough" }));
    c.ok("add_operation", json!({ "kind": "3D Finish", "tool": "BN-0600", "source": "block", "name": "Finish" }));

    let generated = rows(&c.ok("generate", json!({}))["generated"]);
    let verify = c.ok("verify", json!({}));
    let held: Vec<String> = rows(&verify["held_by"]).iter().filter_map(|n| n.as_str().map(str::to_owned)).collect();
    // The repro: without a held operation the test would prove nothing.
    assert!(!held.is_empty(), "the default 3D ops in a vise hold the post: {verify}");
    assert_eq!(verify["ok"], json!(false), "{verify}");

    let job = c.ok("get_job", json!({}));
    for (surface, list) in
        [("generate", generated), ("verify", rows(&verify["operations"])), ("get_job", rows(&job["operations"]))]
    {
        assert_eq!(list.len(), 2, "{surface}: two operations: {list:?}");
        for row in &list {
            let name = row["name"].as_str().unwrap_or_default();
            if held.iter().any(|h| h == name) {
                assert_eq!(row["status"], json!("unsafe"), "{surface}: {name} is held by its own warnings: {row}");
                assert!(row["blocking"].as_u64().unwrap_or(0) > 0, "{surface}: {name} counts its blocking warnings: {row}");
            } else {
                assert_eq!(row["status"], json!("ok"), "{surface}: {name} holds nothing: {row}");
            }
        }
    }
    // The generate reply counts the warnings.
    for row in rows(&c.ok("generate", json!({ "name": "Rough" }))["generated"]) {
        let (all, blocking) = (row["warning_count"].as_u64(), row["blocking"].as_u64());
        assert!(all.is_some() && blocking.is_some() && all >= blocking, "generate counts the warnings: {row}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_long_stock_fits_when_the_vise_is_turned_90_degrees() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 400.0, "dz": 20.0 } }));

    let why = c.refused("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true }));
    assert!(why.contains("400.000 mm across the jaws"), "{why}");
    assert!(why.contains("90 degrees"), "refusal names the 90 degree turn: {why}");

    let placed = c.ok("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true, "turn_deg": 90.0 }));
    assert_eq!(placed["vise"]["opening"], json!(60.0), "{placed}");
    assert_eq!(placed["origin"], json!([-30.0, 0.0, 0.0]), "{placed}");
    let z = placed["rotation"][2].as_f64().expect("rot z");
    let w = placed["rotation"][3].as_f64().expect("rot w");
    assert!((z - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-5 && (w - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-5, "{placed}");

    let placed270 = c.ok("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true, "turn_deg": -90.0 }));
    assert_eq!(placed270["vise"]["opening"], json!(60.0), "{placed270}");
    assert_eq!(placed270["origin"], json!([30.0, 0.0, 0.0]), "{placed270}");

    let bad_angle = c.refused("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true, "turn_deg": 45.0 }));
    assert!(bad_angle.contains("0, 90, 180 or 270"), "{bad_angle}");

    let no_fit = c.refused("add_builtin_vise", json!({ "size": "6 in", "turn_deg": 90.0 }));
    assert!(no_fit.contains("fit_to_stock"), "{no_fit}");
}

/// #9363: the steps of the issue. The corner of the model box is the
/// part's, with the vise placed before the origin or after it.
#[test]
fn the_model_box_origin_stays_on_the_part_beside_a_vise() {
    let dir = std::env::temp_dir().join(format!("camcraft-mcp-model-box-vise-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let stl = dir.join("block.stl");
    write_block_stl(&stl);
    let vise = json!({ "size": "6 in", "setup": "OP1", "position": [0.0, 20.0, -19.05], "opening": 40.0 });
    let corner = json!({ "setup": "OP1", "source": "model_box", "point": "corner" });
    for vise_first in [false, true] {
        let mut c = Client::new();
        c.ok("import_model", json!({ "path": stl }));
        c.ok("add_setup", json!({ "name": "OP1" }));
        if vise_first {
            c.ok("add_builtin_vise", vise.clone());
        }
        c.ok("place_setup_origin", corner.clone());
        if !vise_first {
            c.ok("add_builtin_vise", vise.clone());
            // The same corner again: the origin is there already.
            let why = c.refused("place_setup_origin", corner.clone());
            assert!(why.contains("already holds that origin"), "{why}");
        }
        let job = c.ok("get_job", json!({}));
        assert_eq!(job["setups"][0]["wcs"]["origin"], json!([-20.0, -20.0, 0.0]), "vise first: {vise_first}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The moves of the setup page by MCP: the part turned in the vise, the stock raised
/// on parallels, and a vise that holds the stock only turned. Each is one undo step.
/// The stock is 120 x 40 x 15 about the block; turned it is 40 x 120.
#[test]
fn the_part_turns_in_the_vise_and_the_stock_goes_up_over_mcp() {
    let dir = std::env::temp_dir().join(format!("camcraft-mcp-turn-in-vise-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let stl = dir.join("block.stl");
    write_block_stl(&stl);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl }));
    c.ok("add_setup", json!({}));
    c.ok("set_stock", json!({ "box": { "dx": 120.0, "dy": 40.0, "dz": 15.0 } }));
    let placed = c.ok("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true }));
    let vise = placed["fixture"].as_str().expect("a name").to_owned();
    let jaw = placed["vise"]["jaw_height"].as_f64().expect("a height");
    assert_eq!((placed["vise"]["opening"].as_f64(), &placed["origin"]), (Some(40.0), &json!([0.0, 20.0, 0.0])));

    let quarter = json!({ "deg": [0.0, 0.0, 90.0], "pivot": "part_centre", "in_vise": true });
    let why = c.refused("turn_part", quarter.clone());
    assert!(why.contains("\"by\": true"), "{why}");
    let mut by = quarter;
    by["by"] = json!(true);
    // At another angle the jaws would close on two edges of the block, and the answer said "closed".
    for deg in [37.0, 0.5] {
        let mut skew = by.clone();
        skew["deg"] = json!([0.0, 0.0, deg]);
        let why = c.refused("turn_part", skew);
        assert!(why.contains(&vise) && why.contains("no flat face: turn the part by 90 degrees, or without the vise"), "{why}");
    }
    let turned = c.ok("turn_part", by);
    assert_eq!((&turned["closed"][0]["fixture"], &turned["closed"][0]["opening"], &turned["not_moved"]), (&json!(vise), &json!([40.0, 120.0]), &json!([])), "{turned}");
    let now = c.ok("set_vise", json!({ "name": vise, "from_stock": true }));
    assert_eq!(now["vise"]["opening"], json!(120.0), "it was closed on the stock already: {now}");
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));

    let raised = c.ok("set_vise", json!({ "name": vise, "above": 5.0 }));
    let high = raised["parallels"].as_f64().expect("a pair");
    assert!((high - (jaw + 5.0 - 15.0)).abs() < 1e-6, "{raised}");
    let why = c.refused("set_vise", json!({ "name": vise, "above": 5.0, "opening": 40.0 }));
    assert!(why.contains("stands alone"), "{why}");
    let why = c.refused("set_vise", json!({ "name": vise, "above": -80.0 }));
    assert!(why.contains("zero or more"), "{why}");
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));

    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 300.0, "dz": 15.0 } }));
    let why = c.refused("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true }));
    assert!(why.contains("turn to 90"), "{why}");
    let why = c.refused("add_builtin_vise", json!({ "size": "6 in", "turn_part": true }));
    assert!(why.contains("fit_to_stock"), "{why}");
    let both = c.ok("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true, "turn_part": true }));
    let name = both["fixture"].as_str().expect("the new vise").to_owned();
    let now = c.ok("set_vise", json!({ "name": name, "from_stock": true }));
    assert_eq!(now["vise"]["opening"], json!(40.0), "{now}");
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    let why = c.refused("add_builtin_vise", json!({ "size": "6 in", "fit_to_stock": true }));
    assert!(why.contains("turn to 90"), "one undo step takes the vise and the turn: {why}");
    let _ = std::fs::remove_dir_all(&dir);
}
