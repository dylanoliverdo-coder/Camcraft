//! 3D Finish `waterlines` MCP round-trip (moved out of `mcp.rs` to keep `mcp.rs` under its line budget).
//! Provenance: existing test from `crates/app/tests/mcp.rs`.

use super::{Client, tmp_dir, write_box_stl};
use serde_json::json;

#[test]
fn waterlines_rides_list_add_edit_generate_and_undo() {
    let dir = tmp_dir("waterlines_mcp");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let kinds = c.ok("list_operation_types", json!({ "kind": "3D Finish" }));
    let fields = kinds["kinds"][0]["fields"].as_array().expect("fields array");
    let wf = fields.iter().find(|f| f["name"] == "waterlines").expect("waterlines listed");
    assert_eq!(wf["type"], json!("boolean"));
    assert_eq!(wf["default"], json!(true));

    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    let add = c.ok("add_operation", json!({ "kind": "3D Finish", "tool": "BN-0600" }));
    let op = add["operation"].as_str().expect("op name").to_string();
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["params"]["finish3d"]["waterlines"], json!(true));

    let edit = c.ok("edit_operation", json!({ "name": op, "params": { "waterlines": false } }));
    assert_eq!(edit["params"]["finish3d"]["waterlines"], json!(false));
    let bad = c.refused("edit_operation", json!({ "name": op, "params": { "waterlines": "off" } }));
    assert!(!bad.is_empty());

    let generated = c.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let notes = generated["generated"][0]["notes"]
        .as_array()
        .expect("notes exposed in generate output");
    assert!(
        notes.iter().any(|n| n.as_str().is_some_and(|s| s.starts_with(camcraft_app::finishing3d::WATERLINES_OFF_NOTE))),
        "uncut steep flanks note must surface in generate output: {notes:?}"
    );

    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["params"]["finish3d"]["waterlines"], json!(true));

    let add_off = c.ok("add_operation", json!({
        "kind": "3D Finish",
        "name": "FinishOff",
        "tool": "BN-0600",
        "params": { "waterlines": false }
    }));
    assert_eq!(add_off["operation"], json!("FinishOff"));
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][1]["params"]["finish3d"]["waterlines"], json!(false));
    let _ = std::fs::remove_dir_all(&dir);
}

/// #7051: a path note that `generate` answers (here the uncut-flank note of
/// `waterlines: false`; the refused ring entries ride the same `notes`) is
/// read back by every later `get_job`, after a generate of a different
/// operation and after a save and an open; a clean generate clears it.
#[test]
fn get_job_keeps_the_path_notes_that_generate_answered() {
    let dir = tmp_dir("waterlines_notes_job");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "BN-0600" }));
    let p = json!({ "waterlines": false });
    c.ok("add_operation", json!({ "kind": "3D Finish", "name": "Off", "tool": "BN-0600", "params": p }));
    let generated = c.ok("generate", json!({ "name": "Off" }));
    let notes = generated["generated"][0]["notes"].clone();
    let off = camcraft_app::finishing3d::WATERLINES_OFF_NOTE;
    let has_off = |v: &serde_json::Value| v.as_array().is_some_and(|a| a.iter().any(|n| n.as_str().is_some_and(|s| s.starts_with(off))));
    assert!(has_off(&notes), "generate answers the note: {generated}");
    for _ in 0..2 {
        let job = c.ok("get_job", json!({}));
        assert_eq!(job["operations"][0]["name"], json!("Off"));
        assert_eq!(job["operations"][0]["notes"], notes, "each get_job reads the note: {job}");
    }
    let short = c.ok("get_job", json!({ "summary": true }));
    assert_eq!(short["operations"][0]["notes"], notes, "the summary keeps it: {short}");

    // A generate of a different operation leaves the note of "Off" as it is.
    c.ok("add_operation", json!({ "kind": "3D Finish", "name": "On", "tool": "BN-0600" }));
    c.ok("generate", json!({ "name": "On" }));
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["notes"], notes, "{job}");

    // The note is saved with the path and loads back.
    let path = dir.join("notes.camproj");
    c.ok("save_project", json!({ "path": path.display().to_string() }));
    let mut d = Client::new();
    d.ok("open_project", json!({ "path": path.display().to_string() }));
    let job = d.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["notes"], notes, "after open: {job}");

    // A clean generate replaces the note: get_job reads what generate answers.
    c.ok("edit_operation", json!({ "name": "Off", "params": { "waterlines": true } }));
    let clean = c.ok("generate", json!({ "name": "Off" }));
    assert!(!has_off(&clean["generated"][0]["notes"]), "{clean}");
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][0]["notes"], clean["generated"][0]["notes"], "{job}");
    assert!(!has_off(&job["operations"][0]["notes"]), "{job}");

    // A path without a note gives a row without the key, not an empty list.
    c.ok("add_tool", json!({ "catalog": "EM-1200-2FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "name": "Top", "tool": "EM-1200-2FL" }));
    let face = c.ok("generate", json!({ "name": "Top" }));
    assert_eq!(face["generated"][0]["status"], json!("ok"), "{face}");
    assert!(face["generated"][0].get("notes").is_none(), "{face}");
    let job = c.ok("get_job", json!({}));
    assert_eq!(job["operations"][2]["name"], json!("Top"));
    assert!(job["operations"][2].get("notes").is_none(), "{job}");
    let _ = std::fs::remove_dir_all(&dir);
}
