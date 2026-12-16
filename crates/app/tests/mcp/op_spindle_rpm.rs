//! #5172: per-operation spindle speed override over MCP and script:
//! add_operation params, edit_operation params, null clear, undo,
//! get_job readback, posted G-code, and refusals.
//! Provenance: our own MCP and posting contract.
//!
//! Gate map: covers app::mcp (add_operation, edit_operation, get_job, post), app::script.

use super::{Client, tmp_dir};
use serde_json::{Value, json};

#[test]
fn op_spindle_rpm_round_trips_over_mcp_posts_and_undoes() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 50.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));

    // Blank by default; tool's speed (12000 rpm) posts.
    let f1 = c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "Face1" }));
    assert!(f1.get("spindle_rpm").is_none());

    // Set in add_operation params like feed and plunge_feed.
    let f2 = c.ok("add_operation", json!({
        "kind": "Face",
        "tool": "EM-0400-2FL",
        "name": "Face2",
        "params": { "feed": 900.0, "plunge_feed": 300.0, "spindle_rpm": 5400.0 }
    }));
    assert_eq!(f2["spindle_rpm"], json!(5400.0));

    let job = c.ok("get_job", json!({}));
    let ops = job["operations"].as_array().expect("ops");
    let j1 = ops.iter().find(|o| o["key"] == "Face1").expect("Face1");
    let j2 = ops.iter().find(|o| o["key"] == "Face2").expect("Face2");
    assert_eq!(j1["spindle_rpm"], Value::Null);
    assert_eq!(j2["spindle_rpm"], json!(5400.0));

    // Summary omits null spindle_rpm on Face1 and keeps 5400 on Face2.
    let summary = c.ok("get_job", json!({ "summary": true }));
    let sops = summary["operations"].as_array().expect("summary ops");
    let sj1 = sops.iter().find(|o| o["key"] == "Face1").expect("Face1 summary");
    let sj2 = sops.iter().find(|o| o["key"] == "Face2").expect("Face2 summary");
    assert!(sj1.get("spindle_rpm").is_none(), "summary drops null: {sj1}");
    assert_eq!(sj2["spindle_rpm"], json!(5400.0));

    c.ok("generate", json!({}));
    let dir = tmp_dir("op_spindle_rpm");
    let nc = dir.join("out.nc");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let gcode = std::fs::read_to_string(&nc).expect("nc");
    assert!(gcode.contains("S12000"), "Face1 uses tool rpm:\n{gcode}");
    assert!(gcode.contains("S5400"), "Face2 uses override rpm:\n{gcode}");

    // edit_operation changes only spindle_rpm without making the op stale.
    let edited = c.ok("edit_operation", json!({
        "name": "Face2",
        "params": { "spindle_rpm": 6200.0 }
    }));
    assert_eq!(edited["spindle_rpm"], json!(6200.0));
    assert_eq!(edited["status"], json!("ok"), "spindle_rpm keeps generation stamp");
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let gcode2 = std::fs::read_to_string(&nc).expect("nc2");
    assert!(gcode2.contains("S6200"), "edited override posts:\n{gcode2}");

    // Undo restores 5400; clearing with null restores tool's 12000.
    c.ok("undo", json!({}));
    let after_undo = c.ok("get_job", json!({}))["operations"]
        .as_array()
        .and_then(|a| a.iter().find(|o| o["key"] == "Face2"))
        .and_then(|o| o["spindle_rpm"].as_f64());
    assert_eq!(after_undo, Some(5400.0));

    let cleared = c.ok("edit_operation", json!({
        "name": "Face2",
        "params": { "spindle_rpm": null }
    }));
    assert_eq!(cleared["spindle_rpm"], Value::Null);
    c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let gcode3 = std::fs::read_to_string(&nc).expect("nc3");
    assert!(!gcode3.contains("S5400") && !gcode3.contains("S6200"), "cleared override posts tool rpm:\n{gcode3}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn op_spindle_rpm_refuses_bad_values_and_non_spindle_tools() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 50.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_tool", json!({ "catalog": "PRB-0400" }));

    for bad in [json!(0.0), json!(-100.0), json!("fast")] {
        let why = c.refused("add_operation", json!({
            "kind": "Face",
            "tool": "EM-0400-2FL",
            "params": { "spindle_rpm": bad }
        }));
        assert!(why.contains("spindle"), "{bad}: {why}");
    }
    let why = c.refused("add_operation", json!({
        "kind": "Probe",
        "tool": "PRB-0400",
        "params": { "spindle_rpm": 1000.0 }
    }));
    assert!(why.contains("spindle"), "probe must refuse spindle override: {why}");
}

/// A tapping cycle feeds at the tool's pitch x rpm, so `add_operation` and
/// `edit_operation` refuse `spindle_rpm` on a tapping operation by name.
#[test]
fn op_spindle_rpm_is_refused_on_a_tapping_operation() {
    const REFUSAL: &str = "a tapping cycle feeds at the tool's pitch x rpm";
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 50.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "TAP-M6" }));
    c.ok("add_tool", json!({ "catalog": "DR-0500" }));

    for cycle in ["auto", "tap", "floating_tap"] {
        let why = c.refused("add_operation", json!({
            "kind": "drill", "tool": "TAP-M6", "name": "T",
            "params": { "cycle": cycle, "spindle_rpm": 1800.0 }
        }));
        assert!(why.contains(REFUSAL) && why.contains("TAP-M6"), "{cycle}: {why}");
    }

    c.ok("add_operation", json!({ "kind": "drill", "tool": "TAP-M6", "name": "Tap1" }));
    let why = c.refused("edit_operation", json!({ "name": "Tap1", "params": { "spindle_rpm": 1800.0 } }));
    assert!(why.contains(REFUSAL), "{why}");
    let why = c.refused("edit_operation", json!({ "name": "Tap1", "params": { "cycle": "tap", "spindle_rpm": 1800.0 } }));
    assert!(why.contains(REFUSAL), "{why}");

    // A drill with an override cannot be given a tapping cycle.
    let d = c.ok("add_operation", json!({
        "kind": "drill", "tool": "DR-0500", "name": "Drill1",
        "params": { "cycle": "drill", "spindle_rpm": 1800.0 }
    }));
    assert_eq!(d["spindle_rpm"], json!(1800.0));
    let why = c.refused("edit_operation", json!({ "name": "Drill1", "params": { "cycle": "tap" } }));
    assert!(why.contains(REFUSAL), "{why}");
    let job = c.ok("get_job", json!({}));
    let ops = job["operations"].as_array().expect("ops");
    let tap = ops.iter().find(|o| o["key"] == "Tap1").expect("Tap1");
    assert_eq!(tap["spindle_rpm"], Value::Null, "no refused call left an override");
}
