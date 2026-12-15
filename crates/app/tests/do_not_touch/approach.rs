//! #5747: the opening traverse from the tool-change position (unknown X/Y,
//! the post sends Z and then X/Y) is judged against each 'Do not touch'
//! item. An item away from the cut whose top plus its clearance stands
//! above that traverse refuses the post by name; a higher clearance plane
//! posts.
//! Provenance: original synthetic plate, tower and tool dimensions.

use super::do_not_touch_support::{Client, setup_plate_and_tower_on};
use serde_json::json;

/// A Face of a plate at X/Y [20..60], clear of the tower at [-6..6] (top
/// Z 24), with the tower's top protected at `dnt` mm and the clearance
/// plane at `clearance_z`. Generation succeeds: no cut or link comes near
/// the tower.
fn face_beside_tower(tag: &str, clearance_z: f64, dnt: f64) -> (std::path::PathBuf, Client) {
    let (dir, mut c, _plate_top, tower_top_face, _edge, _vert) = setup_plate_and_tower_on(tag, [20.0, 20.0, 60.0, 60.0]);
    let added = c.ok("add_operation", json!({
        "kind": "Face",
        "tool": "SteppedMill",
        "source": "plate",
        "params": {
            "stepover": 4.0,
            "cut_z": { "reference": "fixed", "offset": 20.0 },
            "clearance_z": { "reference": "fixed", "offset": clearance_z }
        }
    }));
    let op = added["operation"].as_str().expect("op name").to_owned();
    c.ok("set_operation_do_not_touch", json!({
        "operation": op,
        "clearance": dnt,
        "picks": [{ "model": "tower", "id": tower_top_face }]
    }));
    let generated = c.ok("generate", json!({ "name": op }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    (dir, c)
}

#[test]
fn opening_traverse_under_a_protected_item_refuses_the_post_by_name() {
    // Tower top 24 + 5 mm clearance = 29 > the 26 mm traverse.
    let (dir, mut c) = face_beside_tower("approach_low", 26.0, 5.0);
    let nc = dir.join("low.nc");
    let why = c.refused("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    assert!(why.contains("tower") && why.contains("Do not touch") && why.contains("opening traverse"), "refusal must name the item and the traverse: {why}");
    assert!(why.contains("29.000"), "refusal must name the height the plane must reach: {why}");
    assert!(!nc.exists(), "a refused post writes no NC output");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn opening_traverse_over_a_protected_item_posts() {
    // Tower top 24 + 5 mm clearance = 29 < the 35 mm traverse.
    let (dir, mut c) = face_beside_tower("approach_clear", 35.0, 5.0);
    let nc = dir.join("clear.nc");
    let posted = c.ok("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    assert!(posted["lines"].as_u64().is_some_and(|n| n > 0), "{posted}");
    let _ = std::fs::remove_dir_all(&dir);
}
