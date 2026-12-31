//! `set_tilt_from_face` (#6918), driven in-process over the server's
//! JSON-RPC handler: a picked flat face of a block sets a Face
//! operation's Tool axis A and B so the tool stands square to the face,
//! the Plane origin stays as it was, each pick is one undo step, and a
//! refused pick (an edge, two faces, an unknown operation, a kind without
//! a tilt) changes nothing. The face refusals themselves are pinned on the
//! shared reader (`commands_undo/tilt_face_solve.rs`).
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use super::{Client, tmp_dir, write_box_stl};
use serde_json::{Value, json};

/// The (A, B) of a tool answer or a stored tilt, to 1e-9 degrees.
fn ab(v: &Value) -> (f64, f64) {
    let n = |k: &str| v[k].as_f64().unwrap_or_else(|| panic!("no {k}: {v}"));
    ((n("a_deg") * 1e9).round() / 1e9, (n("b_deg") * 1e9).round() / 1e9)
}

fn tilt(c: &mut Client) -> Value {
    let job = c.ok("get_job", json!({}));
    job["operations"][0]["params"]["face"]["tilt"].clone()
}

/// The id of the block face whose outward normal is `n`.
fn face_along(c: &mut Client, n: [f64; 3]) -> Value {
    let f = c.ok("list_features", json!({ "model": "block", "kinds": ["faces"] }));
    let id = f["faces"]
        .as_array()
        .and_then(|fs| fs.iter().find(|fa| fa["normal"] == json!(n)))
        .and_then(|fa| fa["id"].as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| panic!("no face along {n:?}: {f}"));
    json!({ "model": "block", "id": id })
}

fn block() -> Client {
    let dir = tmp_dir("tiltface");
    let stl = dir.join("block.stl");
    write_box_stl(&stl);
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL", "source": "block" }));
    c
}

#[test]
fn a_picked_face_sets_a_and_b_keeps_the_origin_and_undoes_in_one_step() {
    let mut c = block();
    assert_eq!(tilt(&mut c), Value::Null, "a new Face has no tilt");
    // The underside: A 0, B 180; a new tilt sits at the origin.
    let under = face_along(&mut c, [0.0, 0.0, -1.0]);
    let out = c.ok("set_tilt_from_face", json!({ "name": "Face1", "face": under }));
    assert_eq!(ab(&out), (0.0, 180.0), "{out}");
    assert_eq!(out["origin"], json!([0.0, 0.0, 0.0]), "{out}");
    assert_eq!(out["face_height"], json!(0.0), "the underside lies on Z 0: {out}");
    let t = tilt(&mut c);
    assert_eq!(ab(&t), (0.0, 180.0), "{t}");
    // A hand-set origin stays through the next pick.
    c.ok("edit_operation", json!({ "name": "Face1", "params": { "tilt": { "origin": [5.0, -2.0, 15.0] } } }));
    let side = face_along(&mut c, [0.0, 1.0, 0.0]);
    let out = c.ok("set_tilt_from_face", json!({ "name": "Face1", "face": side }));
    assert_eq!(ab(&out), (-90.0, 0.0), "+Y wall: {out}");
    let h = out["face_height"].as_f64().unwrap_or(f64::NAN);
    assert!((h - 22.0).abs() < 1e-9, "the +Y wall is 22 mm from the origin along +Y: {out}");
    let t = tilt(&mut c);
    assert_eq!(t["origin"], json!([5.0, -2.0, 15.0]), "the pick keeps the origin: {t}");
    assert_eq!(ab(&t), (-90.0, 0.0), "{t}");
    // One undo takes back exactly the pick.
    c.ok("undo", json!({}));
    let t = tilt(&mut c);
    assert_eq!((ab(&t), t["origin"].clone()), ((0.0, 180.0), json!([5.0, -2.0, 15.0])), "{t}");
}

#[test]
fn refused_picks_name_the_cause_and_change_nothing() {
    let mut c = block();
    let under = face_along(&mut c, [0.0, 0.0, -1.0]);
    c.ok("set_tilt_from_face", json!({ "name": "Face1", "face": under }));
    let before = tilt(&mut c);
    let f = c.ok("list_features", json!({ "model": "block", "kinds": ["chains"] }));
    let edge = f["chains"][0]["id"].as_str().map(str::to_owned).unwrap_or_else(|| panic!("an edge: {f}"));
    let why = c.refused("set_tilt_from_face", json!({ "name": "Face1", "face": { "model": "block", "id": edge } }));
    assert!(why.contains("is an edge"), "{why}");
    let why = c.refused("set_tilt_from_face", json!({ "name": "Nope", "face": under }));
    assert!(why.contains("no operation named 'Nope'"), "{why}");
    let why = c.refused("set_tilt_from_face", json!({ "name": "Face1", "face": [under.clone(), under.clone()] }));
    assert!(why.contains("pick one flat face"), "{why}");
    c.ok("add_tool", json!({ "catalog": "DR-0400" }));
    c.ok("add_operation", json!({ "kind": "drill", "tool": "DR-0400", "source": "block", "name": "D1" }));
    let why = c.refused("set_tilt_from_face", json!({ "name": "D1", "face": under }));
    assert!(why.contains("has no Tilted plane (3+2)"), "{why}");
    assert_eq!(tilt(&mut c), before, "a refused pick changes nothing");
}
