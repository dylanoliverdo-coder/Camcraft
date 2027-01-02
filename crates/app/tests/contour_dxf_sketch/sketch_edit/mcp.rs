//! #4581 over the MCP tools: `move_profile_chains` and `split_profile`
//! with their replies, undo and redo, the stale dependent operation, the
//! saved project, an SVG drawing and the refusals.
//!
//! Provenance: our own tests over our own tools.

use serde_json::{json, Value};

use camcraft_app::machining2d::Lead;
use camcraft_app::mcp::Server;
use camcraft_app::operation::{self, Height, HeightReference, OpParams, OpType};
use camcraft_app::project;

use super::{crossing, sheet};

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = self.server.handle(&msg).expect("a request gets a response");
        let result = &reply["result"];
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

    fn profiles(&mut self) -> Vec<String> {
        let job = self.ok("get_job", json!({}));
        job["profiles"].as_array().expect("profiles").iter().filter_map(|p| p["profile"].as_str().map(str::to_owned)).collect()
    }

    fn status(&mut self, operation: &str) -> String {
        let job = self.ok("get_job", json!({}));
        let row = job["operations"].as_array().expect("operations").iter().find(|o| o["name"] == json!(operation)).expect("the operation");
        row["status"].as_str().unwrap_or_default().to_owned()
    }
}

fn tmp_dir(tag: &str) -> std::path::PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("camcraft-sketch-edit-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp dir");
    p
}

fn write(dir: &std::path::Path, file: &str, text: &str) -> String {
    let path = dir.join(file);
    std::fs::write(&path, text).expect("write the drawing");
    path.display().to_string()
}

fn sheet_client() -> Client {
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("set_stock", json!({ "box": { "dx": 300.0, "dy": 240.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c
}

/// A 2D Contour that cuts 2 mm down from the stock top, with no lead.
fn contour_params() -> Value {
    let mut params = operation::seed_params(OpType::Contour.ordinal());
    if let OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, lead, tolerance, .. } = &mut params {
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
        *retract_z = Height::of(HeightReference::TopOfStock, 5.0);
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = Height::of(HeightReference::TopOfStock, -2.0);
        *stepdown = 2.0;
        *lead = Lead::None;
        *tolerance = 0.005;
    }
    project::params_to_json(&params)["contour"].clone()
}

fn hole_ids(features: &Value) -> Vec<String> {
    let chains = features["chains"].as_array().expect("chains");
    chains.iter().filter(|c| c["nesting"] == json!("hole")).filter_map(|c| c["id"].as_str().map(str::to_owned)).collect()
}

/// #10168: nor to a hole whose outline is only a HATCH.
#[test]
fn list_features_gives_no_role_in_a_hatch() {
    let dir = tmp_dir("hatch-roles");
    let job = super::super::open_contours::hatch_only();
    for (dxf, role) in [(&job.closed, json!("hole")), (&job.open, Value::Null)] {
        let mut c = sheet_client();
        c.ok("import_dxf", json!({ "path": write(&dir, "plate.dxf", dxf) }));
        let features = c.ok("list_features", json!({ "model": "plate" }));
        let hole = features["chains"].as_array().expect("chains").iter().find(|c| c["layer"] == json!("ring")).expect("the hole");
        assert_eq!(hole["nesting"], role);
        assert_eq!(hole["nesting_error"].as_str().is_some_and(|why| why.contains("a HATCH on layer 'fill'")), role.is_null(), "{hole}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// #9580: `list_features` gives no role to a hole whose outline is broken, and says why.
#[test]
fn list_features_gives_no_role_in_a_broken_outline() {
    let dir = tmp_dir("roles");
    for (tag, end, role) in [("good", "0", json!("hole")), ("gap", "0.05", Value::Null)] {
        let line = |x: &str, y: &str, u: &str, v: &str| format!("0\nLINE\n8\nouter\n10\n{x}\n20\n{y}\n11\n{u}\n21\n{v}\n");
        let sides = line("0", "0", "100", "0") + &line("100", "0", "100", "60") + &line("100", "60", "0", "60") + &line("0", "60", "0", end);
        let hole = "0\nCIRCLE\n8\nholes\n10\n50\n20\n30\n40\n10\n";
        let dxf = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{sides}{hole}0\nENDSEC\n0\nEOF\n");
        let mut c = sheet_client();
        c.ok("import_dxf", json!({ "path": write(&dir, "plate.dxf", &dxf) }));
        let features = c.ok("list_features", json!({ "model": "plate" }));
        let chains = features["chains"].as_array().expect("chains");
        let hole = chains.iter().find(|c| c["layer"] == json!("holes")).expect("the hole");
        assert_eq!(hole["nesting"], role, "{tag}");
        let why = hole["nesting_error"].as_str().unwrap_or_default();
        assert_eq!(why.contains("not closed: on layer 'outer'"), tag == "gap", "{tag}: {why}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_mcp_tools_move_chains_and_split_a_profile_and_a_dependent_operation_reads_stale() {
    let dir = tmp_dir("mcp");
    let mut c = sheet_client();
    c.ok("import_dxf", json!({ "path": write(&dir, "sheet.dxf", &sheet()) }));
    let picked = hole_ids(&c.ok("list_features", json!({ "model": "sheet" })));
    assert_eq!(picked.len(), 2);

    // An operation that cuts one hole, generated.
    c.ok("add_operation", json!({ "kind": "2D Contour", "tool": "EM-0400-2FL", "source": "sheet", "name": "Cut", "params": contour_params() }));
    c.ok("set_operation_geometry", json!({ "operation": "Cut", "picks": [{ "model": "sheet", "id": picked[0] }] }));
    c.ok("generate", json!({ "name": "Cut" }));
    assert_eq!(c.status("Cut"), "ok");

    // The holes move to a new layer; the reply says the new ids.
    let r = c.ok("move_profile_chains", json!({ "name": "sheet", "chains": picked, "layer": "holes" }));
    assert_eq!(r["profile"], json!("sheet"));
    assert_eq!(r["layers"], json!(["0", "holes"]));
    let moved = r["moved"].as_array().expect("moved");
    assert_eq!(moved.len(), 2);
    assert!(moved.iter().all(|m| picked.iter().any(|id| m["from"] == json!(id)) && m["from"] != m["to"]), "{r}");
    let features = c.ok("list_features", json!({ "model": "sheet" }));
    let on_holes: Vec<&Value> = features["chains"].as_array().expect("chains").iter().filter(|c| c["layer"] == json!("holes")).collect();
    assert_eq!(on_holes.len(), 2);
    assert!(on_holes.iter().all(|c| moved.iter().any(|m| m["to"] == c["id"])), "the reply's ids are the listed ones");

    // The operation's pick is gone with the old id: stale, and generation refuses it by name.
    assert_eq!(c.status("Cut"), "stale");
    let why = c.refused("generate", json!({ "name": "Cut" }));
    assert!(why.contains("is no longer in DXF profile 'sheet' - re-pick it"), "{why}");
    // #6876: as in the app, the refusal is recorded as one undo step.
    assert_eq!(c.status("Cut"), "failed");
    c.ok("undo", json!({}));
    assert_eq!(c.status("Cut"), "stale", "the first undo removes the record");
    c.ok("undo", json!({}));
    assert_eq!(c.status("Cut"), "ok", "undo gives the first ids, so the pick is live again");
    c.ok("redo", json!({}));
    assert_eq!(c.ok("get_job", json!({}))["profiles"][0]["layers"], json!(["0", "holes"]));

    // Refusals name the reason and change nothing.
    let why = c.refused("move_profile_chains", json!({ "name": "sheet", "chains": ["face:0x12"], "layer": "x" }));
    assert!(why.starts_with("move_profile_chains:") && why.contains("takes sketch_chain ids"), "{why}");
    let why = c.refused("move_profile_chains", json!({ "name": "sheet", "chains": [picked[0]], "layer": "x" }));
    assert!(why.contains("is not in the drawing"), "the old id is gone: {why}");
    let why = c.refused("move_profile_chains", json!({ "name": "sheet", "layer": "holes" }));
    assert!(why.contains("already on layer 'holes'"), "{why}");
    let why = c.refused("move_profile_chains", json!({ "name": "sheet", "layers": "x", "layer": "x" }));
    assert!(why.contains("unknown argument \"layers\""), "{why}");
    assert_eq!(c.ok("get_job", json!({}))["profiles"][0]["layers"], json!(["0", "holes"]));

    // The split: two parts in place of the profile, each with its hole on its layer.
    let r = c.ok("split_profile", json!({ "name": "sheet" }));
    assert_eq!(r["split"], json!("sheet"));
    let parts = r["parts"].as_array().expect("parts");
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0]["profile"], json!("sheet part 1"));
    assert_eq!(parts[0]["bounds"], json!({ "min": [10.0, 10.0], "max": [70.0, 50.0] }));
    assert_eq!(parts[1]["bounds"], json!({ "min": [100.0, 10.0], "max": [140.0, 50.0] }));
    assert!(parts.iter().all(|p| p["layers"] == json!(["0", "holes"]) && p["chains"] == json!({ "closed": 2, "open": 0, "rejected": 0 })), "{r}");
    assert_eq!(c.profiles(), ["sheet part 1", "sheet part 2"]);
    assert_eq!(c.status("Cut"), "stale", "its profile is gone");

    // The split document saves and reopens.
    let file = dir.join("split.camproj").display().to_string();
    c.ok("save_project", json!({ "path": file }));
    let mut again = Client { server: Server::new(), next: 1 };
    again.ok("open_project", json!({ "path": file }));
    assert_eq!(again.ok("get_job", json!({}))["profiles"], c.ok("get_job", json!({}))["profiles"]);

    c.ok("undo", json!({}));
    assert_eq!(c.profiles(), ["sheet"]);
    c.ok("redo", json!({}));
    assert_eq!(c.profiles(), ["sheet part 1", "sheet part 2"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_mcp_split_takes_an_svg_drawing_and_refuses_crossing_loops_and_recipes() {
    let dir = tmp_dir("mcp-refusals");
    let mut c = sheet_client();

    // An SVG drawing of two plates splits the same way.
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100mm" height="50mm" viewBox="0 0 100 50"><rect x="5" y="5" width="30" height="30"/><circle cx="20" cy="20" r="5"/><rect x="50" y="5" width="30" height="30"/></svg>"#;
    c.ok("import_svg", json!({ "path": write(&dir, "pair.svg", svg) }));
    let r = c.ok("split_profile", json!({ "name": "pair" }));
    let closed: Vec<&Value> = r["parts"].as_array().expect("parts").iter().map(|p| &p["chains"]["closed"]).collect();
    assert_eq!(closed, [&json!(2), &json!(1)], "the plate with its hole, then the plain plate: {r}");
    assert_eq!(c.profiles(), ["pair part 1", "pair part 2"]);

    // Crossing loops: refused by name, and the profile stays.
    c.ok("import_dxf", json!({ "path": write(&dir, "crossing.dxf", &crossing()) }));
    let before = c.ok("get_job", json!({}))["profiles"].clone();
    let why = c.refused("split_profile", json!({ "name": "crossing" }));
    assert!(why.starts_with("split_profile:") && why.contains("DXF profile 'crossing'") && why.contains("crosses or touches"), "{why}");
    let why = c.refused("split_profile", json!({ "name": "pair part 2" }));
    assert!(why.contains("one top-level loop"), "{why}");
    let why = c.refused("split_profile", json!({ "name": "Stock" }));
    assert!(why.contains("'Stock' is not a DXF profile"), "{why}");

    // A recipe profile is its recipe's outline: its layer and its loops are not edited.
    c.ok("add_sketch_recipe", json!({ "recipe": { "shape": "circle", "diameter": 30.0 }, "position": [200.0, 150.0], "name": "Disc" }));
    let before_recipe = c.ok("get_job", json!({}))["profiles"].clone();
    let disc = c.ok("list_features", json!({ "model": "Disc" }))["chains"][0]["id"].clone();
    for (tool, args) in [("split_profile", json!({ "name": "Disc" })), ("move_profile_chains", json!({ "name": "Disc", "chains": [disc], "layer": "cut" }))] {
        let why = c.refused(tool, args);
        assert!(why.contains("'Disc' is a recipe profile"), "{tool}: {why}");
    }
    let after = c.ok("get_job", json!({}))["profiles"].clone();
    assert_eq!(after, before_recipe);
    assert_eq!(after.as_array().map(Vec::len), before.as_array().map(|rows| rows.len() + 1), "only the recipe was added");
    let _ = std::fs::remove_dir_all(dir);
}
