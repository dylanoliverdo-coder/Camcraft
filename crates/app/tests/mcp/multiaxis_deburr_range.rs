//! #5639: a Multi-Axis Deburr tilt cap or lean outside its range is
//! refused by field name, range and value - on `edit_operation` and on
//! `add_operation` - and `list_operation_types` states the range, so a
//! caller does not find the 85-degree cap by trial.
//! Provenance: our own tests over the MCP surface of the Multi-Axis
//! Deburr command door (`multiaxis_deburr_op::lean_refusal`).

use super::Client;
use camcraft_app::geometry::{cube, Point3};
use serde_json::json;

/// A 40 x 40 x 10 brick, stock from the model, a chamfer mill and one
/// Multi-Axis Deburr `M1` on its seed (30-degree tilt cap).
fn job(dir: &std::path::Path) -> Client {
    let mut s = String::from("solid part\n");
    for t in cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0)).facets.iter() {
        s.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            s.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        s.push_str("  endloop\n endfacet\n");
    }
    s.push_str("endsolid part\n");
    let stl = dir.join("part.stl");
    std::fs::write(&stl, s).expect("write stl");
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("add_tool", json!({ "catalog": "CM-0600-90" }));
    c.ok("add_operation", json!({ "kind": "multi_axis_deburr", "tool": "CM-0600-90", "name": "M1", "source": "part" }));
    c
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-5639-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

#[test]
fn a_tilt_cap_above_85_is_refused_by_field_range_and_value() {
    let dir = temp_dir("edit");
    let mut c = job(&dir);
    let edit = c.ok("edit_operation", json!({ "name": "M1", "params": { "max_tilt_deg": 85.0 } }));
    assert!(edit["params"].to_string().contains("\"max_tilt_deg\":85.0"), "85 is taken: {edit}");

    let before = c.ok("get_job", json!({}))["operations"][0]["params"].clone();
    let why = c.refused("edit_operation", json!({ "name": "M1", "params": { "max_tilt_deg": 86.0 } }));
    assert!(why.contains("max_tilt_deg must be from 0 to 85 degrees (got 86)"), "{why}");
    let why = c.refused("edit_operation", json!({ "name": "M1", "params": { "lag_deg": -1.0 } }));
    assert!(why.contains("lag_deg must be from 0 to 85 degrees (got -1)"), "{why}");
    // Each angle in range, the lean beyond the cap: the relation by name.
    let why = c.refused("edit_operation", json!({ "name": "M1", "params": { "lead_deg": 60.0, "max_tilt_deg": 40.0 } }));
    assert!(why.contains("|lead_deg - lag_deg| must be at most max_tilt_deg"), "{why}");
    assert!(why.contains("lead_deg 60") && why.contains("max_tilt_deg 40"), "{why}");

    // A refused edit changes nothing.
    assert_eq!(c.ok("get_job", json!({}))["operations"][0]["params"], before, "a refused edit changes nothing");

    let why = c.refused("add_operation", json!({
        "kind": "multi_axis_deburr", "tool": "CM-0600-90", "name": "M90", "source": "part",
        "params": { "max_tilt_deg": 90.0 },
    }));
    assert!(why.contains("max_tilt_deg must be from 0 to 85 degrees (got 90)"), "{why}");
    let ops = c.ok("get_job", json!({}))["operations"].as_array().map(Vec::len);
    assert_eq!(ops, Some(1), "a refused add creates nothing");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn list_operation_types_states_the_deburr_angle_ranges() {
    let mut c = Client::new();
    let listed = c.ok("list_operation_types", json!({}));
    let kind = listed["kinds"]
        .as_array()
        .and_then(|k| k.iter().find(|k| k["key"] == "multi_axis_deburr"))
        .cloned()
        .expect("the Multi-Axis Deburr is listed");
    for name in ["max_tilt_deg", "lead_deg", "lag_deg"] {
        let field = kind["fields"]
            .as_array()
            .and_then(|f| f.iter().find(|f| f["name"] == name))
            .cloned()
            .unwrap_or_else(|| panic!("{name} listed: {}", kind["fields"]));
        assert_eq!(field["range"], json!({ "min": 0.0, "max": 85.0, "unit": "deg" }), "{name}: {field}");
    }
    assert_eq!(kind["fields"].as_array().map(|f| f.iter().filter(|f| f.get("range").is_some()).count()), Some(3));
}

// #5637: declared here so the 972-line mcp list does not grow.
#[path = "multiaxis_deburr_holder.rs"]
mod multiaxis_deburr_holder;
