//! #6822: 2D Contour `links` stay-down ramp and omitted `links` defaults over MCP:
//! create, merge-patch update, `null` reset, and unknown-key refusals.
//! Provenance: our own operation and its MCP patch contract (RFC 7396).
//!
//! Gate map: covers app::mcp::edit (patched, add_operation, edit_operation),
//! app::mcp::edit_params (prepare_links_patch, finalize_links_fields, restore_override_defaults),
//! app::project::links (links_full_dto, contour_links_dto),
//! app::project::approach (approach_full_dto).

use super::Client;
use serde_json::{Value, json};

fn setup_client() -> Client {
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 50.0, "dz": 10.0 }, "origin": [40.0, 25.0, -10.0] }));
    c.ok("add_tool", json!({ "catalog": "EM-0200-2FL", "name": "E" }));
    c
}

fn op_params(c: &mut Client, name: &str) -> Value {
    c.ok("get_job", json!({}))["operations"]
        .as_array()
        .and_then(|ops| ops.iter().find(|o| o["name"] == name))
        .expect("named operation")["params"]
        .clone()
}

#[test]
fn contour_add_operation_accepts_listed_links_for_stay_down_ramp() {
    let mut c = setup_client();
    // Exact repro from #6822: listed `links` encoding vs equivalent `level_link`.
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_links",
            "params": { "links": { "transition": "ramp", "level": "keep_down", "ramp_angle": 2.5 } }
        }),
    );
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_legacy",
            "params": { "level_link": "stay_down_ramp", "ramp_angle": 2.5 }
        }),
    );
    assert_eq!(op_params(&mut c, "C_links"), op_params(&mut c, "C_legacy"));

    // Omitting `ramp_angle` inside `links` (keeping default 3.0) also stays valid.
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_default_angle",
            "params": { "links": { "transition": "ramp", "level": "keep_down" } }
        }),
    );
    let p = &op_params(&mut c, "C_default_angle")["contour"];
    assert_eq!(p["level_link"], json!("stay_down_ramp"), "{p}");
    assert!(p.get("ramp_angle").is_none(), "default 3.0 stays omitted in project JSON: {p}");
}

#[test]
fn contour_edit_operation_updates_and_resets_stay_down_ramp_links() {
    let mut c = setup_client();
    c.ok(
        "add_operation",
        json!({
            "kind": "2D Contour",
            "tool": "E",
            "name": "C1",
            "params": { "links": { "transition": "ramp", "level": "keep_down", "ramp_angle": 2.5 } }
        }),
    );

    // Partial `links` update keeps the rest of the stay-down ramp state.
    c.ok("edit_operation", json!({ "name": "C1", "params": { "links": { "ramp_angle": 4.0 } } }));
    let p = &op_params(&mut c, "C1")["contour"];
    assert_eq!(p["level_link"], json!("stay_down_ramp"), "{p}");
    assert_eq!(p["ramp_angle"], json!(4.0), "{p}");

    // Clearing `links.transition` keeps `links.level: keep_down`.
    c.ok("edit_operation", json!({ "name": "C1", "params": { "links": { "transition": null } } }));
    let p = &op_params(&mut c, "C1")["contour"];
    assert_eq!(p["links"]["level"], json!("keep_down"), "{p}");
    assert_eq!(p["links"]["ramp_angle"], json!(4.0), "{p}");
    assert!(p["links"].get("transition").is_none(), "{p}");

    // Resetting `links` to null restores default Planar links, even from stay_down_ramp.
    c.ok("edit_operation", json!({ "name": "C1", "params": { "links": { "transition": "ramp", "level": "keep_down", "ramp_angle": 2.5 } } }));
    assert_eq!(op_params(&mut c, "C1")["contour"]["level_link"], json!("stay_down_ramp"));
    c.ok("edit_operation", json!({ "name": "C1", "params": { "links": null } }));
    let p = &op_params(&mut c, "C1")["contour"];
    assert!(p.get("links").is_none() && p.get("level_link").is_none(), "reset to defaults: {p}");
}

#[test]
fn explicit_default_links_and_unknown_link_keys_follow_contract() {
    let mut c = setup_client();
    // Explicit default values on `links`, `links.approach`, and legacy `level_link`/`ramp_angle` are accepted.
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_defaults",
            "params": {
                "level_link": "retract_reenter",
                "ramp_angle": 3.0,
                "links": {
                    "level": "clearance",
                    "pass": "retract",
                    "ramp_angle": 3.0,
                    "approach": { "ramp_to_depth": false, "control_comp": false }
                }
            }
        }),
    );
    c.ok(
        "add_operation",
        json!({
            "kind": "pocket",
            "tool": "E",
            "name": "P_defaults",
            "params": {
                "links": {
                    "level": "clearance",
                    "pass": "retract",
                    "approach": { "ramp_to_depth": false, "wear_comp": false }
                }
            }
        }),
    );

    // Unknown keys inside `links` or `links.approach`, and `links` on an unlinked op, stay refused.
    let before = c.ok("get_job", json!({}));
    for (tool_call, args, expected_path) in [
        (
            "add_operation",
            json!({ "kind": "contour", "tool": "E", "name": "Bad1", "params": { "links": { "transition": "ramp", "bogus": 1 } } }),
            "links.bogus",
        ),
        (
            "edit_operation",
            json!({ "name": "C_defaults", "params": { "links": { "approach": { "bogus": 1 } } } }),
            "links.approach.bogus",
        ),
        (
            "add_operation",
            json!({ "kind": "face", "tool": "E", "name": "BadFace", "params": { "links": { "level": "keep_down" } } }),
            "links",
        ),
    ] {
        let msg = c.refused(tool_call, args);
        assert!(msg.contains(expected_path), "expected {expected_path} in: {msg}");
    }
    assert_eq!(c.ok("get_job", json!({})), before, "refused patches change nothing");
}

#[test]
fn contour_patch_lands_top_level_ramp_angle_alongside_links() {
    let mut c = setup_client();
    // P1a: add_operation with top-level ramp_angle + links.level keeps ramp_angle.
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_p1a",
            "params": { "ramp_angle": 1.0, "links": { "level": "keep_down" } }
        }),
    );
    let p1a = &op_params(&mut c, "C_p1a")["contour"];
    assert_eq!(p1a["links"]["level"], json!("keep_down"), "{p1a}");
    assert_eq!(p1a["links"]["ramp_angle"], json!(1.0), "{p1a}");

    // P1b: add_operation with top-level ramp_angle + stay-down links keeps ramp_angle.
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_p1b",
            "params": { "ramp_angle": 1.0, "links": { "transition": "ramp", "level": "keep_down" } }
        }),
    );
    let p1b = &op_params(&mut c, "C_p1b")["contour"];
    assert_eq!(p1b["level_link"], json!("stay_down_ramp"), "{p1b}");
    assert_eq!(p1b["ramp_angle"], json!(1.0), "{p1b}");

    // P1c: edit_operation on a 2.5 deg stay_down_ramp with top-level ramp_angle + links.pass.
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_p1c",
            "params": { "level_link": "stay_down_ramp", "ramp_angle": 2.5 }
        }),
    );
    c.ok(
        "edit_operation",
        json!({
            "name": "C_p1c",
            "params": { "ramp_angle": 1.0, "links": { "pass": "keep_down" } }
        }),
    );
    let p1c = &op_params(&mut c, "C_p1c")["contour"];
    assert_eq!(p1c["links"]["ramp_angle"], json!(1.0), "{p1c}");
    assert_eq!(p1c["links"]["pass"], json!("keep_down"), "{p1c}");
}

#[test]
fn contour_legacy_edits_unshadow_nested_links_and_contradictions_refuse() {
    let mut c = setup_client();
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_helix",
            "params": { "links": { "transition": "helix", "level": "keep_down", "ramp_angle": 2.5 } }
        }),
    );
    // P2a: top-level ramp_angle updates nested links.ramp_angle.
    c.ok("edit_operation", json!({ "name": "C_helix", "params": { "ramp_angle": 1.0 } }));
    let p2a = &op_params(&mut c, "C_helix")["contour"];
    assert_eq!(p2a["links"]["ramp_angle"], json!(1.0), "{p2a}");
    assert_eq!(p2a["links"]["transition"], json!("helix"), "{p2a}");

    // P2b: level_link: retract_reenter clears shadowed transition/level while keeping ramp_angle.
    c.ok("edit_operation", json!({ "name": "C_helix", "params": { "level_link": "retract_reenter" } }));
    let p2b = &op_params(&mut c, "C_helix")["contour"];
    assert!(p2b.get("level_link").is_none(), "{p2b}");
    assert_eq!(p2b["links"]["ramp_angle"], json!(1.0), "{p2b}");
    assert!(p2b["links"].get("transition").is_none() && p2b["links"].get("level").is_none(), "{p2b}");

    // P2c: level_link: stay_down_ramp clears shadowed helix transition and updates to stay_down_ramp.
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_helix2",
            "params": { "links": { "transition": "helix", "level": "keep_down", "ramp_angle": 2.5 } }
        }),
    );
    c.ok("edit_operation", json!({ "name": "C_helix2", "params": { "level_link": "stay_down_ramp" } }));
    let p2c = &op_params(&mut c, "C_helix2")["contour"];
    assert_eq!(p2c["level_link"], json!("stay_down_ramp"), "{p2c}");
    assert_eq!(p2c["ramp_angle"], json!(2.5), "{p2c}");
    assert!(p2c.get("links").is_none(), "{p2c}");

    // Contradictory dual-key patches are refused by name and leave state untouched.
    let before = c.ok("get_job", json!({}));
    for (args, expected) in [
        (
            json!({ "kind": "contour", "tool": "E", "name": "BadAngle", "params": { "ramp_angle": 1.0, "links": { "ramp_angle": 2.0 } } }),
            &["ramp_angle", "links.ramp_angle"][..],
        ),
        (
            json!({ "kind": "contour", "tool": "E", "name": "BadTrans", "params": { "level_link": "stay_down_ramp", "links": { "transition": "helix" } } }),
            &["level_link", "links.transition"][..],
        ),
        (
            json!({ "kind": "contour", "tool": "E", "name": "BadLevel", "params": { "level_link": "retract_reenter", "links": { "level": "keep_down" } } }),
            &["level_link", "links.level"][..],
        ),
    ] {
        let msg = c.refused("add_operation", args);
        for key in expected {
            assert!(msg.contains(key), "expected {key} in: {msg}");
        }
    }
    assert_eq!(c.ok("get_job", json!({})), before);
}

#[test]
fn approach_compensation_flags_refuse_conflict_and_switch_cleanly() {
    let mut c = setup_client();
    // P3b: add_operation with both control_comp and wear_comp true is refused on Contour and Pocket.
    for kind in ["contour", "pocket"] {
        let msg = c.refused(
            "add_operation",
            json!({
                "kind": kind,
                "tool": "E",
                "name": format!("Bad_{kind}"),
                "params": { "links": { "approach": { "control_comp": true, "wear_comp": true } } }
            }),
        );
        assert!(msg.contains("links.approach.control_comp") && msg.contains("links.approach.wear_comp"), "{msg}");
    }

    // P3a: edit_operation setting wear_comp: true while control_comp: true is active is refused.
    c.ok(
        "add_operation",
        json!({
            "kind": "contour",
            "tool": "E",
            "name": "C_comp",
            "params": { "links": { "approach": { "control_comp": true } } }
        }),
    );
    let before = c.ok("get_job", json!({}));
    let msg = c.refused(
        "edit_operation",
        json!({ "name": "C_comp", "params": { "links": { "approach": { "wear_comp": true } } } }),
    );
    assert!(msg.contains("links.approach.control_comp") && msg.contains("links.approach.wear_comp"), "{msg}");
    assert_eq!(c.ok("get_job", json!({})), before);

    // Explicit switch with control_comp: false lands Compensation::Wear.
    c.ok(
        "edit_operation",
        json!({ "name": "C_comp", "params": { "links": { "approach": { "control_comp": false, "wear_comp": true } } } }),
    );
    let ap = &op_params(&mut c, "C_comp")["contour"]["links"]["approach"];
    assert_eq!(ap["wear_comp"], json!(true), "{ap}");
    assert!(ap.get("control_comp").is_none(), "{ap}");

    // Reverse conflict (setting control_comp: true while wear_comp: true is active) is also refused.
    let msg = c.refused(
        "edit_operation",
        json!({ "name": "C_comp", "params": { "links": { "approach": { "control_comp": true } } } }),
    );
    assert!(msg.contains("links.approach.control_comp") && msg.contains("links.approach.wear_comp"), "{msg}");

    // Clearing wear_comp with null while setting control_comp: true switches back cleanly.
    c.ok(
        "edit_operation",
        json!({ "name": "C_comp", "params": { "links": { "approach": { "wear_comp": null, "control_comp": true } } } }),
    );
    let ap = &op_params(&mut c, "C_comp")["contour"]["links"]["approach"];
    assert_eq!(ap["control_comp"], json!(true), "{ap}");
    assert!(ap.get("wear_comp").is_none(), "{ap}");
}
