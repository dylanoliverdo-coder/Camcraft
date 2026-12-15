//! `align_model_to_z_plane` (#4565), driven in-process over the server's
//! JSON-RPC handler: one model's picked face turned down onto the active
//! setup's Z = 0 through `AlignModelToZPlane`, the other model left where
//! it is, one undo step, every refusal named. The transform is the same
//! one the command and the Model page land on (the solver is shared).
//!
//! Part of the `mcp` suite; its Gate map is in `tests/mcp.rs`.

use camcraft_app::mcp::Server;

use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const TOL: f64 = 1e-9;

fn tmp_dir(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("camcraft-mcp-modelalign-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp dir");
    p
}

/// A `2x` by `2y` by `z` box as ASCII STL, centered in XY, z from 0.
fn write_box_stl(path: &Path, (x, y, z): (f64, f64, f64)) {
    let v = |i: usize| -> [f64; 3] {
        [if i & 1 == 0 { -x } else { x }, if i & 2 == 0 { -y } else { y }, if i & 4 == 0 { 0.0 } else { z }]
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut s = String::from("solid box\n");
    for q in quads {
        for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
            s.push_str(" facet normal 0 0 0\n  outer loop\n");
            for i in tri {
                let p = v(i);
                s.push_str(&format!("   vertex {} {} {}\n", p[0], p[1], p[2]));
            }
            s.push_str("  endloop\n endfacet\n");
        }
    }
    s.push_str("endsolid box\n");
    std::fs::write(path, s).expect("write stl");
}

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn new() -> Self {
        let mut c = Self { server: Server::new(), next: 1 };
        c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
        c
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.server.handle(&msg).expect("a request gets a response")
    }

    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let reply = self.request("tools/call", json!({ "name": name, "arguments": args }));
        let result = &reply["result"];
        assert!(result.is_object(), "tools/call answers with a result: {reply}");
        let is_err = result["isError"] == json!(true);
        let body = if is_err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() };
        (is_err, body)
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let (err, body) = self.call(name, args);
        assert!(!err, "{name} refused: {body}");
        body
    }

    fn refused(&mut self, name: &str, args: Value) -> String {
        let (err, body) = self.call(name, args);
        assert!(err, "{name} should have refused, got {body}");
        body.as_str().unwrap_or_default().to_owned()
    }

    /// The named model's world bounds, as get_job reports them.
    fn bounds(&mut self, name: &str) -> Value {
        let job = self.ok("get_job", json!({}));
        let models = job["models"].as_array().cloned().unwrap_or_default();
        let model = models.iter().find(|m| m["name"] == json!(name));
        model.map(|m| m["bounds"].clone()).unwrap_or_else(|| panic!("no model {name}: {job}"))
    }
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

/// The face id whose bounds lie on `axis` (0..3) at exactly `v`.
fn face_at(f: &Value, axis: usize, v: f64) -> String {
    f["faces"]
        .as_array()
        .and_then(|fs| fs.iter().find(|fa| fa["bounds"]["min"][axis] == json!(v) && fa["bounds"]["max"][axis] == json!(v)))
        .and_then(|fa| fa["id"].as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| panic!("no face at axis {axis} = {v}: {f}"))
}

#[test]
fn align_model_to_z_plane_lands_one_model_undoes_and_refuses_by_name() {
    let dir = tmp_dir("box");
    let (block, other, vise) = (dir.join("block.stl"), dir.join("other.stl"), dir.join("vise.stl"));
    write_box_stl(&block, (20.0, 20.0, 15.0));
    write_box_stl(&other, (5.0, 5.0, 5.0));
    write_box_stl(&vise, (4.0, 4.0, 4.0));
    let mut c = Client::new();
    for p in [&block, &other, &vise] {
        c.ok("import_model", json!({ "path": p.display().to_string() }));
    }
    c.ok("move_model", json!({ "name": "other", "position": [200.0, 0.0, 30.0] }));
    c.ok("move_model", json!({ "name": "vise", "position": [-200.0, 0.0, 0.0] }));
    c.ok("add_fixture", json!({ "model": "vise" }));
    c.ok("add_setup", json!({}));
    let tools = c.request("tools/list", json!({}))["result"]["tools"].clone();
    let listed = tools.as_array().is_some_and(|t| t.iter().any(|t| t["name"] == json!("align_model_to_z_plane")));
    assert!(listed, "align_model_to_z_plane is listed");

    let f = c.ok("list_features", json!({ "model": "block", "kinds": ["faces", "chains", "vertices"] }));
    let wall = json!({ "model": "block", "id": face_at(&f, 1, -20.0) });
    let (block0, other0) = (c.bounds("block"), c.bounds("other"));

    // The front wall (y = -20, outside -Y) goes down onto Z 0: a quarter
    // turn about X through the block's bounds centre, then up by 12.5.
    let got = c.ok("align_model_to_z_plane", json!({ "name": "block", "face": wall }));
    assert_eq!(got["model"], json!("block"), "{got}");
    assert_eq!(got["setup"], json!("Setup1"), "{got}");
    assert_eq!(got["target_normal"], json!([0.0, 0.0, -1.0]), "{got}");
    assert_eq!(got["stock"], json!([]), "no stock is declared, so none follows: {got}");
    let q = got["pose"]["rotation"].as_array().expect("rotation");
    let half = std::f64::consts::FRAC_1_SQRT_2;
    assert!((num(&q[0]).abs() - half).abs() < TOL && (num(&q[3]).abs() - half).abs() < TOL, "{got}");
    assert!(num(&q[0]) * num(&q[3]) > 0.0, "the turn is +90 about X: {got}");
    // Centre (0, 0, 7.5) stays in X and Y; the wall lands on Z 0, so the
    // 40 mm depth now stands up from the plane.
    let b = c.bounds("block");
    for (got, want) in [(&b["min"][2], 0.0), (&b["max"][2], 40.0), (&b["min"][1], -7.5), (&b["max"][1], 7.5), (&b["min"][0], -20.0)] {
        assert!((num(got) - want).abs() < TOL, "bounds {b}");
    }
    assert_eq!(c.bounds("other"), other0, "the other model did not move");

    // The same call again is refused by name and adds no step.
    let again = c.refused("align_model_to_z_plane", json!({ "name": "block", "face": wall }));
    assert!(again.contains("already"), "{again}");
    // One undo takes the whole alignment back; redo lands it again.
    c.ok("undo", json!({}));
    assert_eq!(c.bounds("block"), block0, "one undo restores the block");
    c.ok("redo", json!({}));
    assert_eq!(c.bounds("block"), b, "redo replays the solved pose");
    c.ok("undo", json!({}));

    // Face up, orientation only: the wall looks along +Z and the bounds
    // centre keeps its place.
    let up = c.ok("align_model_to_z_plane", json!({ "name": "block", "face": wall, "direction": "up", "place_at_zero": false, "setup": "Setup1" }));
    assert_eq!(up["target_normal"], json!([0.0, 0.0, 1.0]), "{up}");
    let b = c.bounds("block");
    assert!((num(&b["min"][2]) + 12.5).abs() < TOL && (num(&b["max"][2]) - 27.5).abs() < TOL, "{b}");
    c.ok("undo", json!({}));
    assert_eq!(c.bounds("block"), block0);

    // Refusals, by name; none enters history.
    let edge = f["chains"][0]["id"].as_str().expect("an edge chain");
    let msg = c.refused("align_model_to_z_plane", json!({ "name": "block", "face": { "model": "block", "id": edge } }));
    assert!(msg.contains("is an edge"), "{msg}");
    let vertex = f["vertices"][0]["id"].as_str().expect("a vertex");
    let msg = c.refused("align_model_to_z_plane", json!({ "name": "block", "face": { "model": "block", "id": vertex } }));
    assert!(msg.contains("is a vertex"), "{msg}");
    let of = c.ok("list_features", json!({ "model": "other", "kinds": ["faces"] }));
    let foreign = json!({ "model": "other", "id": face_at(&of, 2, 35.0) });
    let msg = c.refused("align_model_to_z_plane", json!({ "name": "block", "face": foreign }));
    assert!(msg.contains("is on 'other'"), "{msg}");
    let vf = c.ok("list_features", json!({ "model": "vise", "kinds": ["faces"] }));
    let steel = json!({ "model": "vise", "id": face_at(&vf, 2, 4.0) });
    let msg = c.refused("align_model_to_z_plane", json!({ "name": "vise", "face": steel }));
    assert!(msg.contains("'vise' is a fixture"), "{msg}");
    let msg = c.refused("align_model_to_z_plane", json!({ "name": "block", "face": wall, "direction": "sideways" }));
    assert!(msg.contains("\"direction\""), "{msg}");
    let msg = c.refused("align_model_to_z_plane", json!({ "name": "block", "face": wall, "setup": "Nope" }));
    assert!(msg.contains("no setup named 'Nope'"), "{msg}");
    let msg = c.refused("align_model_to_z_plane", json!({ "name": "nothing", "face": wall }));
    assert!(msg.contains("nothing"), "{msg}");
    let msg = c.refused("align_model_to_z_plane", json!({ "name": "block" }));
    assert!(msg.contains("\"face\" is required"), "{msg}");
    assert_eq!(c.bounds("block"), block0, "no refusal moved the block");
    // The step under the refusals is still the add_setup, not an alignment.
    c.ok("undo", json!({}));
    assert_eq!(c.bounds("block"), block0, "the refusals entered no history");
}
