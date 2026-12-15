//! #5637: a library holder at a projection shorter than the tool (the
//! shank goes into the holder) is judged by its own outline in the
//! Multi-Axis Deburr planner, as verify reads it - not by the two
//! cylinders that enclose it. A holder that does reach the part still
//! blocks, and the refusal names the holder, not the edge pick.
//! Provenance: our own tests over the MCP surface (`set_tool_holder`,
//! `generate`, `verify`); the part is a plain block written by the test.

use super::super::Client;
use camcraft_app::geometry::{cube, Point3};
use serde_json::{json, Value};

/// A 120 x 60 x 36 block on Z 0, stock from the model, the tilt-head
/// machine, the 6 mm chamfer mill `CM6` (flutes 10, shank 40) with no
/// holder, and a Multi-Axis Deburr `Corner` of the vertical outside
/// corner at X 120, Y 0 with the given tilt cap.
#[allow(clippy::approx_constant)] // the width 1.4142 is the issue's own number, as typed
fn job(tag: &str, max_tilt_deg: f64) -> (Client, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("camcraft-5637-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let mut s = String::from("solid part\n");
    for t in cube(Point3::new(0.0, 0.0, 0.0), Point3::new(120.0, 60.0, 36.0)).facets.iter() {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid part\n");
    let path = dir.join("part.stl");
    std::fs::write(&path, s).expect("write stl");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": path.display().to_string() }));
    c.ok("load_machine", json!({ "builtin": "Tilt-head 5-axis" }));
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("add_tool", json!({ "catalog": "CM-0600-90", "name": "CM6", "holder": "none" }));
    c.ok("add_operation", json!({ "kind": "multi_axis_deburr", "name": "Corner", "tool": "CM6", "source": "part", "params": {
        "width": 1.4142, "clearance_z": { "reference": "top_of_stock", "offset": 200 }, "axis_mode": "axis5", "max_tilt_deg": max_tilt_deg,
    } }));
    let near = |v: &Value, want: f64| v.as_f64().is_some_and(|x| (x - want).abs() < 1e-6);
    let f = c.ok("list_features", json!({ "model": "part", "kinds": ["chains"] }));
    let corner = f["chains"]
        .as_array()
        .and_then(|chains| {
            chains.iter().find(|ch| {
                let b = &ch["bounds"];
                near(&b["min"][0], 120.0) && near(&b["max"][0], 120.0) && near(&b["min"][1], 0.0) && near(&b["max"][1], 0.0)
            })
        })
        .and_then(|ch| ch["id"].as_str())
        .expect("the vertical corner chain at X 120, Y 0")
        .to_owned();
    c.ok("set_operation_geometry", json!({ "operation": "Corner", "picks": [{ "model": "part", "id": corner }] }));
    (c, dir)
}

#[test]
fn a_library_holder_at_a_short_projection_is_judged_by_its_own_outline() {
    let (mut c, dir) = job("own-outline", 85.0);
    let bare = c.ok("generate", json!({ "name": "Corner" }));
    assert_eq!(bare["generated"][0]["status"], json!("ok"), "{bare}");
    // Flutes 10 + shank 40 = 50: at projection 25 and 45 the shank goes
    // into the holder. Before #5637 these two were refused ("the picked
    // edges hold no exposed edge"); only projection 50 was cut.
    for projection in [25.0, 45.0, 50.0] {
        c.ok("set_tool_holder", json!({ "tool": "CM6", "library": "CAT40 Shrink 8 mm", "projection": projection }));
        let made = c.ok("generate", json!({ "name": "Corner" }));
        assert_eq!(made["generated"][0]["status"], json!("ok"), "projection {projection}: {made}");
        assert_eq!(made["generated"][0].get("notes"), None, "projection {projection}: nothing is skipped: {made}");
        let v = c.ok("verify", json!({ "name": "Corner" }));
        assert_eq!(v["ok"], json!(true), "projection {projection}: {v}");
        assert_eq!(v["findings"], json!([]), "projection {projection}: {v}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_holder_that_reaches_the_part_is_refused_by_the_holder_not_by_the_pick() {
    // A drawn D50 holder whose foot is 11 above the tip, 1 mm above the
    // flutes. Inside a 45-degree tilt cap its lower rim is in the block
    // on each pose of the vertical corner. The corner cuts with no holder.
    let (mut c, dir) = job("reaches", 45.0);
    let bare = c.ok("generate", json!({ "name": "Corner" }));
    assert_eq!(bare["generated"][0]["status"], json!("ok"), "{bare}");
    c.ok("set_tool_holder", json!({ "tool": "CM6", "points": [
        { "z": 11.0, "r": 0.0 }, { "z": 11.0, "r": 25.0 }, { "z": 80.0, "r": 25.0 }, { "z": 80.0, "r": 0.0 },
    ] }));
    let why = c.refused("generate", json!({ "name": "Corner" }));
    assert!(why.contains("no pose reaches the picked edges"), "{why}");
    assert!(why.contains("of them by the shank or holder alone"), "{why}");
    assert!(why.contains("check the holder and its projection"), "{why}");
    assert!(!why.contains("no exposed edge"), "the pick is not the cause: {why}");
    let _ = std::fs::remove_dir_all(dir);
}
