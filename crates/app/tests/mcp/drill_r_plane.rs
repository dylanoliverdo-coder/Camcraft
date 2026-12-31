//! #5613: a new Drill operation defaults its R plane (`top_z`) to a clear
//! gap above the model top (2 mm), MCP schemas explain that `top_z` is the
//! drilling R plane, and an R plane set on the top of a hole emits a note
//! instead of silently posting `R0.` with zero approach gap or tap run-in.
//!
//! Provenance: clean-room test fixture (100 x 60 x 20 block with four 5 mm
//! holes in the top face) over RS-274 / ISO 6983 canned cycles (`G81`, `G84`)
//! and CamCraft's own MCP server; no vendor material consulted.

use super::common::solid_part::{cap, circle, rect, walls};
use super::{tmp_dir, Client};
use camcraft_app::geometry::Triangle;
use serde_json::{json, Value};

/// A 100 x 60 x 20 block (`[-50..50, -30..30, 0..20]`) with four 5 mm blind
/// holes, 15 mm deep (`z = 5..20`), in the top face. Under corner G54 at
/// `(-50, -30, 20)` the top face sits at program `Z0.` and the first hole
/// stands at `X20. Y15.`.
pub(super) fn write_four_hole_block_stl(path: &std::path::Path) {
    let mut f: Vec<Triangle> = Vec::new();
    let outer = rect(-50.0, -30.0, 50.0, 30.0);
    cap(&outer, None, 0.0, false, &mut f);
    walls(&outer, 0.0, 20.0, true, &mut f);
    let quadrants = [
        (rect(-50.0, -30.0, 0.0, 0.0), (-30.0, -15.0)),
        (rect(0.0, -30.0, 50.0, 0.0), (30.0, -15.0)),
        (rect(0.0, 0.0, 50.0, 30.0), (30.0, 15.0)),
        (rect(-50.0, 0.0, 0.0, 30.0), (-30.0, 15.0)),
    ];
    for (quad, center) in quadrants {
        let hole = circle(center, 2.5, 64);
        cap(&quad, Some(&hole), 20.0, true, &mut f);
        walls(&hole, 5.0, 20.0, false, &mut f);
        cap(&hole, None, 5.0, true, &mut f);
    }
    let mut stl = String::from("solid block\n");
    for t in &f {
        stl.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            stl.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        stl.push_str("  endloop\n endfacet\n");
    }
    stl.push_str("endsolid block\n");
    std::fs::write(path, stl).expect("write block stl");
}

fn block_job(dir: &std::path::Path) -> Client {
    let stl = dir.join("block.stl");
    write_four_hole_block_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("set_wcs", json!({ "origin": [-50.0, -30.0, 20.0] }));
    c.ok("add_tool", json!({ "catalog": "DR-0500" }));
    c.ok("add_tool", json!({ "catalog": "TAP-M6" }));
    c
}

fn cycle_line<'a>(program: &'a str, word: &str) -> &'a str {
    program
        .lines()
        .find(|l| l.split_whitespace().any(|w| w == word))
        .unwrap_or_else(|| panic!("missing {word} line in:\n{program}"))
}

fn notes_of(generated: &Value, name: &str) -> Vec<String> {
    generated["generated"]
        .as_array()
        .and_then(|ops| ops.iter().find(|o| o["name"] == name))
        .and_then(|o| o["notes"].as_array())
        .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

#[test]
fn a_new_drill_on_top_face_holes_posts_an_r_plane_above_the_face() {
    let dir = tmp_dir("drill-default-r-plane");
    let mut c = block_job(&dir);

    c.ok("add_operation", json!({
        "kind": "drill", "tool": "DR-0500", "source": "block", "name": "TapDrill",
        "params": { "cycle": "drill" }
    }));
    let det_drill = c.ok("detect_holes", json!({ "name": "TapDrill" }));
    assert_eq!(det_drill["holes"], json!(4), "{det_drill}");

    c.ok("add_operation", json!({
        "kind": "drill", "tool": "TAP-M6", "source": "block", "name": "Tap",
        "params": { "cycle": "tap", "bottom_z": { "reference": "top_of_model", "offset": -12.0 } }
    }));
    let det_tap = c.ok("detect_holes", json!({ "name": "Tap" }));
    assert_eq!(det_tap["holes"], json!(4), "{det_tap}");

    let generated = c.ok("generate", json!({}));
    assert!(
        notes_of(&generated, "TapDrill").iter().all(|n| !n.starts_with("R plane on hole top:")),
        "default R plane above face emits no on-top note: {generated}"
    );
    assert!(
        notes_of(&generated, "Tap").iter().all(|n| !n.starts_with("R plane on hole top:")),
        "default R plane above face emits no on-top note: {generated}"
    );

    let v = c.ok("verify", json!({}));
    assert_eq!(v["ok"], json!(true), "{v}");

    let nc = dir.join("out.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Haas" }));
    let program = std::fs::read_to_string(&nc).expect("posted haas nc");
    let _ = std::fs::remove_dir_all(&dir);

    let g81 = cycle_line(&program, "G81");
    let g84 = cycle_line(&program, "G84");
    assert!(
        g81.split_whitespace().any(|w| w == "R2."),
        "new Drill must post R2. above the Z0 top face, not R0.:\n{g81}\n\nfull program:\n{program}"
    );
    assert!(
        g84.split_whitespace().any(|w| w == "R2."),
        "new Tap must post R2. above the Z0 top face for run-in, not R0.:\n{g84}\n\nfull program:\n{program}"
    );
    let golden = include_str!("../golden/nc/haas/drill_default_r_plane.nc").replace("\r\n", "\n");
    assert_eq!(program.replace("\r\n", "\n"), golden, "Haas default Drill R-plane golden");
}

#[test]
fn explicit_r_plane_on_the_hole_top_posts_and_emits_a_note() {
    let dir = tmp_dir("drill-r-plane-on-top");
    let mut c = block_job(&dir);
    let on_face = json!({ "reference": "top_of_model", "offset": 0.0 });

    c.ok("add_operation", json!({
        "kind": "drill", "tool": "DR-0500", "source": "block", "name": "TapDrill",
        "params": { "cycle": "drill", "top_z": on_face }
    }));
    c.ok("detect_holes", json!({ "name": "TapDrill" }));

    c.ok("add_operation", json!({
        "kind": "drill", "tool": "TAP-M6", "source": "block", "name": "Tap",
        "params": {
            "cycle": "tap",
            "top_z": { "reference": "top_of_model", "offset": 0.0 },
            "bottom_z": { "reference": "top_of_model", "offset": -12.0 }
        }
    }));
    c.ok("detect_holes", json!({ "name": "Tap" }));

    let generated = c.ok("generate", json!({}));
    let drill_notes = notes_of(&generated, "TapDrill");
    let tap_notes = notes_of(&generated, "Tap");
    assert!(
        drill_notes.iter().any(|n| n.starts_with("R plane on hole top:")),
        "R plane on hole top must emit a note for Drill: {drill_notes:?}"
    );
    assert!(
        tap_notes.iter().any(|n| n.starts_with("R plane on hole top:") && n.contains("run-in")),
        "R plane on hole top must emit a note mentioning tap run-in: {tap_notes:?}"
    );

    let v = c.ok("verify", json!({}));
    assert_eq!(v["ok"], json!(true), "on-face R plane still verifies: {v}");
    let nc = dir.join("out.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Haas" }));
    let program = std::fs::read_to_string(&nc).expect("posted haas nc");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(cycle_line(&program, "G81").split_whitespace().any(|w| w == "R0."), "{program}");
    assert!(cycle_line(&program, "G84").split_whitespace().any(|w| w == "R0."), "{program}");
}

#[test]
fn mcp_schema_and_list_operation_types_say_top_z_is_the_drill_r_plane() {
    let mut c = Client::new();
    let listed = c.ok("list_operation_types", json!({ "kind": "drill" }));
    let drill = &listed["kinds"][0];
    assert_eq!(drill["key"], json!("drill"), "{listed}");
    let top_z = drill["fields"]
        .as_array()
        .and_then(|fs| fs.iter().find(|f| f["name"] == "top_z"))
        .cloned()
        .expect("drill lists top_z");
    assert_eq!(
        top_z["default"],
        json!({ "reference": "top_of_model", "offset": 2.0 }),
        "drill top_z defaults 2 mm above model top: {top_z}"
    );
    let desc = top_z["description"].as_str().unwrap_or_default();
    assert!(
        desc.contains("R plane") && desc.contains("feed"),
        "drill top_z description must name the R plane: {top_z}"
    );
    let note = drill["note"].as_str().unwrap_or_default();
    assert!(note.contains("top_z") && note.contains("R plane"), "drill kind note must explain top_z: {drill}");

    let tools = c.request("tools/list", json!({}))["result"]["tools"]
        .as_array()
        .cloned()
        .expect("tools/list");
    for tool_name in ["add_operation", "edit_operation"] {
        let tool = tools
            .iter()
            .find(|t| t["name"] == tool_name)
            .unwrap_or_else(|| panic!("missing tool {tool_name}"));
        let pdesc = tool["inputSchema"]["properties"]["params"]["description"]
            .as_str()
            .unwrap_or_default();
        assert!(
            pdesc.contains("Drill") && pdesc.contains("top_z") && pdesc.contains("R plane"),
            "{tool_name} params schema must say top_z is Drill's R plane: {pdesc}"
        );
    }
}

#[test]
fn hole_pattern_drill_defaults_r_plane_2mm_above_stock_top() {
    let dir = tmp_dir("drill-pattern-r-plane");
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "DR-0500" }));
    c.ok("add_hole_pattern", json!({
        "kind": "Drill", "tool": "DR-0500", "name": "PatternDrill",
        "pattern": { "points": [[0.0, 0.0], [20.0, 0.0]] },
        "diameter": 5.0, "depth": 10.0,
        "params": { "cycle": "drill" }
    }));
    let job = c.ok("get_job", json!({}));
    assert_eq!(
        job["operations"][0]["params"]["drill"]["top_z"],
        json!({ "reference": "top_of_stock", "offset": 2.0 }),
        "stock-only hole pattern keeps the 2 mm R clearance: {job}"
    );
    let generated = c.ok("generate", json!({}));
    assert!(
        notes_of(&generated, "PatternDrill").iter().all(|n| !n.starts_with("R plane on hole top:")),
        "2 mm above stock top emits no on-top note: {generated}"
    );
    let nc = dir.join("pattern.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Haas" }));
    let program = std::fs::read_to_string(&nc).expect("posted haas nc");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(cycle_line(&program, "G81").split_whitespace().any(|w| w == "R22."), "{program}");
}

#[test]
fn faced_stock_credits_prior_cut_before_emitting_on_top_note() {
    let dir = tmp_dir("drill-r-plane-faced-stock");
    let stl = dir.join("block.stl");
    write_four_hole_block_stl(&stl);

    // Raw stock stands 2 mm above the model top (z = 22): without a Face op,
    // default top_z (TopOfModel + 2 = 22) sits right on the raw stock top.
    let mut raw = Client::new();
    raw.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    raw.ok("import_model", json!({ "path": stl.display().to_string() }));
    raw.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 60.0, "dz": 22.0 } }));
    raw.ok("add_tool", json!({ "catalog": "DR-0500" }));
    raw.ok("add_operation", json!({
        "kind": "drill", "tool": "DR-0500", "source": "block", "name": "TapDrill",
        "params": { "cycle": "drill", "bottom_z": { "reference": "top_of_model", "offset": -10.0 } }
    }));
    raw.ok("detect_holes", json!({ "name": "TapDrill" }));
    let raw_gen = raw.ok("generate", json!({}));
    assert!(
        notes_of(&raw_gen, "TapDrill").iter().any(|n| n.starts_with("R plane on hole top:")),
        "uncut 2 mm stock top coincides with R22 and must note: {raw_gen}"
    );

    // After facing the 2 mm stock off down to model top (z = 20), the same
    // default R22 stands 2 mm clear and emits no on-top note.
    let mut faced = Client::new();
    faced.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    faced.ok("import_model", json!({ "path": stl.display().to_string() }));
    faced.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 60.0, "dz": 22.0 } }));
    faced.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    faced.ok("add_tool", json!({ "catalog": "DR-0500" }));
    faced.ok("add_operation", json!({
        "kind": "face", "tool": "EM-0400-2FL", "name": "FaceTop",
        "params": { "cut_z": { "reference": "top_of_model", "offset": 0.0 } }
    }));
    faced.ok("add_operation", json!({
        "kind": "drill", "tool": "DR-0500", "source": "block", "name": "TapDrill",
        "params": { "cycle": "drill", "bottom_z": { "reference": "top_of_model", "offset": -10.0 } }
    }));
    faced.ok("detect_holes", json!({ "name": "TapDrill" }));
    let faced_gen = faced.ok("generate", json!({}));
    assert!(
        notes_of(&faced_gen, "TapDrill").iter().all(|n| !n.starts_with("R plane on hole top:")),
        "prior Face op removes the 2 mm stock so R22 is 2 mm clear: {faced_gen}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
