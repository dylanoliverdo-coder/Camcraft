//! #3592: the MCP tools of a setup's trunnion mount - `set_setup_trunnion`
//! runs the undoable command, `get_setup_trunnion` reads the stated pair
//! and the mount the post stream carries, and bad input is a tool error
//! in the command's own words.
//! Provenance: our own tool surface over this repo's setup commands.
//!
//! Gate map: covers app::mcp::trunnion_tools, app::setup_trunnion.

use super::{Client, tmp_dir};
use serde_json::json;

/// An XYZ mill with an A table rotary about X that carries a C rotary.
fn trunnion_mch() -> String {
    json!({
        "general": { "model": "XYZAC TRUNNION", "vendor": "Camcraft", "kind": "mill" },
        "kinematics": { "default": {
            "units": { "length": "mm", "angle": "degrees" },
            "sign_convention": "table_rh",
            "parts": [{ "id": "base", "name": "table", "type": "table", "parts": [
                { "id": "a", "name": "A", "type": "rotary", "axis": [1.0, 0.0, 0.0], "pivot": [0.0, 12.5, -45.0],
                  "travel": { "min": -110.0, "max": 30.0 },
                  "parts": [{ "id": "c", "name": "C", "type": "rotary", "axis": [0.0, 0.0, 1.0], "offset": [0.0, 0.0, 20.0],
                              "travel": { "min": -360.0, "max": 360.0 } }] },
                { "id": "x", "name": "X", "type": "linear", "travel": { "min": -200.0, "max": 200.0 },
                  "parts": [{ "id": "y", "name": "Y", "type": "linear", "travel": { "min": -150.0, "max": 150.0 } }] },
                { "id": "z", "name": "Z", "type": "linear", "travel": { "min": -200.0, "max": 0.0 }, "safe_retract": 0.0,
                  "parts": [{ "id": "head", "name": "head", "type": "head", "spindle": { "min_speed": 1000.0, "max_speed": 18000.0 } }] }
            ] }]
        } },
        "controller": { "rtcp": false },
        "tooling": { "number_of_tools": 16 }
    })
    .to_string()
}

#[test]
fn the_trunnion_tools_state_read_and_clear_the_mount() {
    let mut c = Client::new();
    let names: Vec<String> = c.request("tools/list", json!({}))["result"]["tools"]
        .as_array()
        .map(|t| t.iter().filter_map(|t| t["name"].as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    for want in ["get_setup_trunnion", "set_setup_trunnion"] {
        assert!(names.iter().any(|n| n == want), "missing tool {want}");
    }
    let dir = tmp_dir("setup_trunnion");
    let mch = dir.join("trunnion.mch");
    std::fs::write(&mch, trunnion_mch()).expect("write the machine file");
    c.ok("load_machine", json!({ "path": mch.display().to_string() }));
    c.ok("add_setup", json!({ "name": "Setup1" }));

    let none = c.ok("get_setup_trunnion", json!({}));
    assert_eq!(none["machine_pivot"], json!([0.0, 12.5, -45.0]), "{none}");
    assert!(none["pivot"].is_null() && none["work_datum"].is_null() && none["effective"].is_null() && none["refused"].is_null(), "{none}");

    let why = c.refused("set_setup_trunnion", json!({ "setup": "Setup1", "pivot": [1.0, 2.0], "work_datum": null }));
    assert!(why.contains("[x, y, z]"), "{why}");
    let why = c.refused("set_setup_trunnion", json!({ "setup": "Setup1", "pivot": null, "work_datum": "table" }));
    assert!(why.contains("c_platter"), "{why}");
    let why = c.refused("set_setup_trunnion", json!({ "setup": "Setup1", "pivot": [0.0, 0.0, 1.0e9], "work_datum": null }));
    assert!(why.contains("trunnion A pivot"), "{why}");
    let why = c.refused("set_setup_trunnion", json!({ "setup": "Setup1", "pivot": [1.0, 2.0, 3.0] }));
    assert!(why.contains("work_datum") && why.contains("required"), "{why}");
    let why = c.refused("set_setup_trunnion", json!({ "setup": "Setup1", "pivot": null, "work_datum": null }));
    assert!(why.contains("already states"), "{why}");

    let set = c.ok("set_setup_trunnion", json!({ "setup": "Setup1", "pivot": [310.0, 75.0, -162.5], "work_datum": "a_pivot" }));
    assert_eq!(set["pivot"], json!([310.0, 75.0, -162.5]), "{set}");
    assert_eq!(set["work_datum"], json!("a_pivot"), "{set}");
    assert_eq!(set["effective"]["a_pivot"], json!([310.0, 75.0, -162.5]), "the setup's pivot wins: {set}");
    assert_eq!(set["effective"]["work_datum"], json!([310.0, 75.0, -162.5]), "{set}");

    let fixed = c.ok("set_setup_trunnion", json!({ "setup": "Setup1", "pivot": null, "work_datum": { "machine": [100.0, 0.0, -100.0] } }));
    assert_eq!(fixed["work_datum"], json!({ "machine": [100.0, 0.0, -100.0] }), "{fixed}");
    assert_eq!(fixed["effective"]["a_pivot"], json!([0.0, 12.5, -45.0]), "the machine file's pivot serves: {fixed}");
    assert_eq!(fixed["effective"]["work_datum"], json!([100.0, 0.0, -100.0]), "{fixed}");

    c.ok("undo", json!({}));
    assert_eq!(c.ok("get_setup_trunnion", json!({}))["work_datum"], json!("a_pivot"), "undo brings the pair back");
    let cleared = c.ok("set_setup_trunnion", json!({ "setup": "Setup1", "pivot": null, "work_datum": null }));
    assert!(cleared["pivot"].is_null() && cleared["effective"].is_null(), "{cleared}");

    // A stated mount with no trunnion under it reads back refused.
    c.ok("set_setup_trunnion", json!({ "setup": "Setup1", "pivot": [1.0, 2.0, 3.0], "work_datum": null }));
    c.ok("load_machine", json!({ "builtin": "VMC 3-axis" }));
    let st = c.ok("get_setup_trunnion", json!({}));
    assert!(st["refused"].as_str().is_some_and(|w| w.contains("is no AC trunnion")), "{st}");
    let _ = std::fs::remove_dir_all(dir);
}
