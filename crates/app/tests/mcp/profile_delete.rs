//! #8609: `delete_profile` deletes a placed DXF or text profile through
//! `DeleteEntity` in one undo step, and refuses by name when the target is
//! not a profile or when an operation still uses it.
//!
//! Provenance: our MCP contract over the undoable `DeleteEntity` command.

use super::{tmp_dir, write_box_stl, Client};
use serde_json::{json, Value};

fn dxf_square() -> &'static str {
    concat!(
        "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n",
        "0\nSECTION\n2\nENTITIES\n",
        "0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n",
        "10\n10\n20\n10\n10\n50\n20\n10\n10\n50\n20\n40\n10\n10\n20\n40\n",
        "0\nENDSEC\n0\nEOF\n",
    )
}

fn client_with_dxf(tag: &str) -> (Client, std::path::PathBuf) {
    let dir = tmp_dir(tag);
    let path = dir.join("plate.dxf");
    std::fs::write(&path, dxf_square()).expect("write dxf");
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 100.0, "dy": 100.0, "dz": 10.0 } }));
    c.ok("import_dxf", json!({ "path": path.display().to_string(), "name": "plate" }));
    (c, dir)
}

fn job_without_history(c: &mut Client) -> Value {
    let mut job = c.ok("get_job", json!({}));
    let fields = job.as_object_mut().expect("job");
    fields.remove("can_undo");
    fields.remove("can_redo");
    job
}

fn assert_refused(c: &mut Client, args: Value, words: &[&str]) {
    let before = c.ok("get_job", json!({}));
    let text = c.refused("delete_profile", args);
    assert!(text.starts_with("delete_profile:"), "handler must refuse: {text}");
    for word in words {
        assert!(text.contains(word), "missing {word}: {text}");
    }
    assert_eq!(c.ok("get_job", json!({})), before, "refusal changes nothing, history included");
}

#[test]
fn delete_profile_is_listed_and_round_trips_dxf_and_text_in_one_undo_step() {
    let (mut c, dir) = client_with_dxf("delete-profile-roundtrip");
    let rows = c.request("tools/list", json!({}));
    let row = rows["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .find(|r| r["name"] == "delete_profile")
        .expect("delete_profile is listed");
    assert_eq!(row["inputSchema"]["required"], json!(["name"]));

    // Delete DXF profile, undo restores it, redo deletes it again.
    let before_dxf = job_without_history(&mut c);
    assert_eq!(c.ok("delete_profile", json!({ "name": "plate" }))["deleted"], "plate");
    let after_dxf = job_without_history(&mut c);
    assert!(after_dxf["profiles"].as_array().expect("profiles").is_empty());
    c.ok("undo", json!({}));
    assert_eq!(job_without_history(&mut c), before_dxf);
    c.ok("redo", json!({}));
    assert_eq!(job_without_history(&mut c), after_dxf);

    // Delete text profile, undo restores it, redo deletes it again.
    c.ok("insert_text", json!({ "text": "HI", "height": 8.0, "name": "label" }));
    let before_text = job_without_history(&mut c);
    assert_eq!(before_text["profiles"].as_array().expect("profiles").len(), 1);
    assert_eq!(c.ok("delete_profile", json!({ "name": "label" }))["deleted"], "label");
    let after_text = job_without_history(&mut c);
    assert!(after_text["profiles"].as_array().expect("profiles").is_empty());
    c.ok("undo", json!({}));
    assert_eq!(job_without_history(&mut c), before_text);
    c.ok("redo", json!({}));
    assert_eq!(job_without_history(&mut c), after_text);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn delete_profile_refuses_unknown_non_profile_and_bad_arguments() {
    let (mut c, dir) = client_with_dxf("delete-profile-bad");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    c.ok("import_model", json!({ "path": stl.display().to_string(), "name": "part" }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "F1" }));

    assert_refused(&mut c, json!({ "name": "ghost" }), &["ghost", "no profile"]);
    assert_refused(&mut c, json!({ "name": "part" }), &["part", "not a profile"]);
    assert_refused(&mut c, json!({ "name": "EM-0400-2FL" }), &["EM-0400-2FL", "not a profile"]);
    assert_refused(&mut c, json!({ "name": "F1" }), &["F1", "not a profile"]);
    assert_refused(&mut c, json!({ "name": "Stock" }), &["Stock", "not a profile"]);

    for args in [
        json!({}),
        json!({ "name": 9 }),
        json!({ "name": "" }),
        json!({ "name": "plate", "typo": true }),
    ] {
        assert_refused(&mut c, args, &[]);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn delete_profile_refuses_an_operation_source_until_released() {
    let (mut c, dir) = client_with_dxf("delete-profile-source");
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "2D Contour", "tool": "EM-0400-2FL", "name": "C1", "source": "plate" }));

    assert_refused(&mut c, json!({ "name": "plate" }), &["profile 'plate'", "operation 'C1'"]);

    // Deleting the operation releases the reference; the profile now deletes.
    c.ok("delete_operation", json!({ "name": "C1" }));
    assert_eq!(c.ok("delete_profile", json!({ "name": "plate" }))["deleted"], "plate");
    assert!(c.ok("get_job", json!({}))["profiles"].as_array().expect("profiles").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn delete_profile_refuses_operation_selection_and_area_boundary() {
    let (mut c, dir) = client_with_dxf("delete-profile-picks");
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    let chain = c.ok("list_features", json!({ "model": "plate" }))["chains"][0]["id"].clone();
    let pick = json!({ "model": "plate", "id": chain });

    // Feature selection on a 2D Contour.
    c.ok("add_operation", json!({ "kind": "2D Contour", "tool": "EM-0400-2FL", "name": "C1" }));
    c.ok("set_operation_geometry", json!({ "operation": "C1", "picks": [pick.clone()] }));
    assert_refused(&mut c, json!({ "name": "plate" }), &["profile 'plate'", "operation 'C1'"]);
    c.ok("undo", json!({}));

    // Area boundary pick on a Face operation.
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "name": "F1" }));
    c.ok(
        "set_operation_area",
        json!({ "operation": "F1", "area": { "extra": [{ "mode": "include", "picks": [pick] }] } }),
    );
    assert_refused(&mut c, json!({ "name": "plate" }), &["profile 'plate'", "operation 'F1'"]);
    let _ = std::fs::remove_dir_all(&dir);
}
