//! External thread milling (#985) driven over MCP; a refused generate is
//! recorded on the operation as one undo step (#6876).
//! Gate map: covers app::mcp, app::commands::operation::record_failure.
//! Provenance: our own tests over the public MCP JSON-RPC surface.

use super::*;

/// #985: an external thread is drivable with the tools that exist - the
/// `external` param on add/edit, `detect_holes` reading bosses for it,
/// the boss door's refusal by name, undo, and generate's refusal of a
/// boss standing in uncut stock.
#[test]
fn external_thread_milling_over_the_tools() {
    let dir = tmp_dir("thread_boss");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "TM-0600-P125" }));
    // #1212: the top on the block's 15 mm top, where the default R plane (top of model) stands.
    let boss = json!({ "xy": [30.0, 30.0], "radius": 4.0, "entry_z": 15.0, "floor_z": 10.0, "through": false });
    // A pin thinner than the thread is deep is refused when the operation is made.
    let pin = json!({ "xy": [30.0, 30.0], "radius": 0.7, "entry_z": 20.0, "floor_z": 10.0, "through": false });
    let msg = c.refused("add_operation", json!({ "kind": "Thread", "tool": "TM-0600-P125", "params": { "external": true, "holes": [pin] } }));
    assert!(msg.contains("thinner than the 0.76675 mm thread is deep"), "{msg}");
    let add = c.ok("add_operation", json!({ "kind": "Thread", "tool": "TM-0600-P125", "params": { "holes": [] } }));
    let name = add["operation"].as_str().expect("the operation's name").to_owned();
    assert!(add["params"]["thread"].get("external").is_none(), "an internal thread writes no flag: {add}");
    let edit = c.ok("edit_operation", json!({ "name": name, "params": { "external": true, "holes": [boss] } }));
    assert_eq!(edit["params"]["thread"]["external"], json!(true));
    // The box has no round wall: detect says so for bosses, by name.
    let msg = c.refused("detect_holes", json!({ "name": name }));
    assert!(msg.contains("no upright round bosses"), "{msg}");
    // Nothing ahead machined round the boss: generate refuses the thread by name.
    let msg = c.refused("generate", json!({ "name": name }));
    assert!(msg.contains("the boss at (30.000, 30.000) is not cleared"), "{msg}");
    // #6876: the refusal is recorded as one undo step, as in the app.
    assert_eq!(c.ok("get_job", json!({}))["operations"][0]["status"], json!("failed"));
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    let job = c.ok("get_job", json!({}));
    assert!(job["operations"][0]["params"]["thread"].get("external").is_none(), "undo restores the internal thread");
}

/// #9151: `add_operation` and `edit_operation` accept skipped-at-default
/// `Thread` fields (such as `thread_starts: 1`, `pass_schedule: "equal"`,
/// and `spring_passes: 0`), while unknown fields stay refused.
#[test]
fn thread_default_params_patch_is_accepted_and_unknown_field_stays_refused() {
    let dir = tmp_dir("thread_9151");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "TM-0600-P125" }));

    let defaults = json!({
        "holes": [],
        "external": false,
        "pass_schedule": "equal",
        "finish_depth": 0.0,
        "spring_passes": 0,
        "depth_allowance": 0.0,
        "spindle_reverse": false,
        "cutter_left_hand": false,
        "thread_starts": 1
    });
    let add = c.ok("add_operation", json!({ "kind": "Thread", "tool": "TM-0600-P125", "params": defaults }));
    let name = add["operation"].as_str().expect("the operation's name").to_owned();
    assert!(add["params"]["thread"].get("thread_starts").is_none(), "default thread_starts stays omitted: {add}");

    let edit8 = c.ok("edit_operation", json!({
        "name": name,
        "params": { "thread_starts": 8, "pass_schedule": "constant_area", "spring_passes": 2 }
    }));
    assert_eq!(edit8["params"]["thread"]["thread_starts"], json!(8));
    assert_eq!(edit8["params"]["thread"]["pass_schedule"], json!("constant_area"));
    assert_eq!(edit8["params"]["thread"]["spring_passes"], json!(2));

    let reset = c.ok("edit_operation", json!({
        "name": name,
        "params": { "thread_starts": 1, "pass_schedule": "equal", "spring_passes": 0 }
    }));
    assert!(reset["params"]["thread"].get("thread_starts").is_none(), "reset thread_starts stays omitted: {reset}");
    assert!(reset["params"]["thread"].get("pass_schedule").is_none(), "reset pass_schedule stays omitted: {reset}");
    assert!(reset["params"]["thread"].get("spring_passes").is_none(), "reset spring_passes stays omitted: {reset}");

    let why_add = c.refused("add_operation", json!({
        "kind": "Thread",
        "tool": "TM-0600-P125",
        "params": { "holes": [], "not_a_real_field": 1 }
    }));
    assert!(why_add.contains("unknown field not_a_real_field"), "{why_add}");

    let why_edit = c.refused("edit_operation", json!({
        "name": name,
        "params": { "not_a_real_field": 1 }
    }));
    assert!(why_edit.contains("unknown field not_a_real_field"), "{why_edit}");
    let _ = std::fs::remove_dir_all(&dir);
}
