//! #4608: `finish_setup_guide`, the New setup guide's Finish over MCP. It
//! checks the live document first; a refusal changes neither the document
//! nor the undo history; a finished guide is one undo step.
//! Provenance: our own tool surface over this repo's guided setup command.
//!
//! Gate map: covers app::mcp::setup_guide_tools, app::mcp::live,
//! app::commands::setup::guide.

use super::{tmp_dir, write_box_stl, Client};
use serde_json::{json, Value};

/// The document without the history flags (undo and redo move those).
fn job(c: &mut Client) -> Value {
    let mut job = c.ok("get_job", json!({}));
    if let Some(o) = job.as_object_mut() {
        o.remove("can_undo");
        o.remove("can_redo");
    }
    job
}

/// A document without setups: a part, legacy stock and one operation
/// that belongs to no declared setup. The add_operation is the last undo step.
fn legacy_doc(tag: &str) -> Client {
    let part = tmp_dir(tag).join("part.stl");
    write_box_stl(&part);
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": part.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 15.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "contour", "tool": "EM-0400-2FL", "name": "C1", "source": "part" }));
    c
}

fn guided(confirm: bool) -> Value {
    json!({
        "builtin": "VMC 3-axis",
        "stock": { "size": [70.0, 50.0, 18.0], "position": [3.0, 4.0, 0.0] },
        "origin": [3.0, 4.0, 18.0],
        "confirm_unassigned_operations": confirm,
    })
}

#[test]
fn guide_first_setup_that_affects_unassigned_operations_is_refused_without_a_trace() {
    let mut c = legacy_doc("guide-refuse");
    let before = job(&mut c);

    let why = c.refused("finish_setup_guide", guided(false));
    assert!(why.contains("unassigned operations") && why.contains("C1"), "{why}");
    assert_eq!(job(&mut c), before, "a refusal leaves the document as it was");

    // The history did not move either: the one undo takes back add_operation.
    c.ok("undo", json!({}));
    let ops = job(&mut c)["operations"].as_array().cloned().unwrap_or_default();
    assert!(ops.is_empty(), "undo after a refusal undoes the step before it: {ops:?}");
}

#[test]
fn guide_confirmed_first_setup_is_one_undo_step() {
    let mut c = legacy_doc("guide-first");
    let before = job(&mut c);

    let done = c.ok("finish_setup_guide", guided(true));
    assert_eq!(done["setup"], json!("Setup1"), "{done}");
    let after = job(&mut c);
    assert_eq!(after["setups"][0]["name"], json!("Setup1"), "{after}");
    assert_ne!(after, before, "the guide changed the document");

    c.ok("undo", json!({}));
    assert_eq!(job(&mut c), before, "one undo takes back the whole guide");
    c.ok("redo", json!({}));
    assert_eq!(job(&mut c), after, "one redo puts the whole guide back");
}

#[test]
fn guide_live_session_asks_before_it_mounts_a_machine() {
    use camcraft_app::mcp::{requires_approval, GateKind};
    assert_eq!(requires_approval("finish_setup_guide", &guided(true)), Some(GateKind::MachineEdit));
    assert_eq!(requires_approval("finish_setup_guide", &json!({ "path": "/m.mch" })), Some(GateKind::MachineEdit));
    assert_eq!(
        requires_approval("finish_setup_guide", &json!({ "builtin": "VMC 3-axis", "post": "Haas" })),
        Some(GateKind::MachineEdit)
    );
    assert_eq!(requires_approval("finish_setup_guide", &json!({ "post": "Haas" })), Some(GateKind::LimitEdit));
    assert_eq!(requires_approval("finish_setup_guide", &json!({ "post": null })), None);
    assert_eq!(requires_approval("finish_setup_guide", &json!({ "origin": [0.0, 0.0, 0.0] })), None);
}

#[test]
fn guide_later_setup_checks_the_live_document_and_refuses_bad_input_by_name() {
    let mut c = legacy_doc("guide-later");
    c.ok("add_setup", json!({}));
    let before = job(&mut c);

    let why = c.refused("finish_setup_guide", json!({ "name": "Setup1" }));
    assert!(why.contains("Setup1"), "{why}");
    let why = c.refused("finish_setup_guide", json!({ "stock": { "size": [0.0, 10.0, 10.0] } }));
    assert!(why.contains("stock"), "{why}");
    let why = c.refused("finish_setup_guide", json!({ "builtin": "No such machine" }));
    assert!(why.contains("No such machine"), "{why}");
    assert_eq!(job(&mut c), before, "refusals leave the document as it was");

    // A later setup does not touch unassigned operations: no confirmation.
    let done = c.ok("finish_setup_guide", json!({ "origin": [1.0, 2.0, 3.0] }));
    assert_eq!(done["setup"], json!("Setup2"), "{done}");
    c.ok("undo", json!({}));
    assert_eq!(job(&mut c), before, "one undo takes back the later setup");
}

#[test]
fn guide_post_sets_setup_own_post_in_one_undo_step() {
    let mut c = legacy_doc("guide-post-ok");
    let tools = c.request("tools/list", json!({}))["result"]["tools"].clone();
    let guide_tool = tools
        .as_array()
        .and_then(|t| t.iter().find(|t| t["name"] == json!("finish_setup_guide")))
        .expect("finish_setup_guide listed");
    assert_eq!(guide_tool["inputSchema"]["properties"]["post"]["type"], json!("string"), "{guide_tool}");

    let before = job(&mut c);
    let why = c.refused("finish_setup_guide", json!({ "post": "Haas" }));
    assert!(why.contains("unassigned operations") && why.contains("C1"), "{why}");
    assert_eq!(job(&mut c), before, "unconfirmed post-only first setup leaves the document unchanged");

    let done = c.ok(
        "finish_setup_guide",
        json!({ "post": "Haas", "confirm_unassigned_operations": true }),
    );
    assert_eq!(done["setup"], json!("Setup1"), "{done}");
    let after = job(&mut c);
    assert_eq!(after["setups"][0]["post"], json!("Haas (built-in)"), "{after}");
    assert_eq!(after["setups"][0]["posts_with"], json!("Haas (built-in)"), "{after}");

    c.ok("undo", json!({}));
    assert_eq!(job(&mut c), before, "one undo takes back the guided setup and its post");
    c.ok("redo", json!({}));
    assert_eq!(job(&mut c), after, "one redo restores the guided setup and its post");

    c.ok("finish_setup_guide", json!({ "post": "Tormach PathPilot" }));
    let both = job(&mut c);
    assert_eq!(both["setups"][1]["name"], json!("Setup2"), "{both}");
    assert_eq!(both["setups"][1]["post"], json!("Tormach PathPilot (built-in)"), "{both}");
    c.ok("undo", json!({}));
    assert_eq!(job(&mut c), after, "one undo takes back Setup2");
}

#[test]
fn guide_unknown_or_non_serving_post_is_refused_without_changing_document() {
    let mut c = legacy_doc("guide-post-bad");
    let before = job(&mut c);

    let why = c.refused(
        "finish_setup_guide",
        json!({ "post": "No Such Post", "confirm_unassigned_operations": true }),
    );
    assert!(why.contains("built-in post No Such Post is not in the registry"), "{why}");
    assert_eq!(job(&mut c), before, "unknown post leaves the document unchanged");

    let why = c.refused(
        "finish_setup_guide",
        json!({ "post": "  ", "confirm_unassigned_operations": true }),
    );
    assert!(why.contains("\"post\" must not be empty") && why.contains("omit \"post\"") && !why.contains("null"), "{why}");
    assert_eq!(job(&mut c), before, "empty post leaves the document unchanged");

    let why = c.refused(
        "finish_setup_guide",
        json!({ "builtin": "VMC 3-axis", "post": "Fanuc Lathe", "confirm_unassigned_operations": true }),
    );
    assert!(why.contains("post Fanuc Lathe does not serve a mill machine"), "{why}");
    assert_eq!(job(&mut c), before, "non-serving post leaves the document unchanged");

    // History did not advance: one undo still takes back add_operation.
    c.ok("undo", json!({}));
    let ops = job(&mut c)["operations"].as_array().cloned().unwrap_or_default();
    assert!(ops.is_empty(), "undo after refusals undoes add_operation: {ops:?}");
}
