//! #5189: a blind hole whose floor is thinner than the spacing of the
//! silhouette's sections, standing over an opening lower in the part, held
//! the post. The silhouette showed the lens the hole shares with the lower
//! opening as open, the lower opening's edge crossed the declared hole, and
//! the gouge law read it as a wall: a bore and a drill that fit the hole
//! were convicted of cutting past the finish surface at every move. A wall
//! that does stand inside a declared hole still holds the post.
//!
//! Gate map: covers app::operation::material_source (the containment
//! kinds' region) through app::mcp's verify.
//!
//! Provenance: two made-up blocks, 60 x 60 x 80 with the top at z = 0,
//! written by an Open CASCADE STEP translator. `blind_over_lower_hole`:
//! a blind hole of 12 mm, 6 deep, at the origin, and a hole of 11 mm from
//! the bottom at (8, 0) that stops at z = -7 - the two overlap in plan and
//! a 1 mm skin parts them, between the section planes at z = -2.5 and
//! z = -7.5. `d_bore_through`: a through hole of 12 mm with a flat at
//! x = 4. Chord and circle distances are elementary geometry.

use camcraft_app::mcp::Server;
use serde_json::{json, Value};

struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn new() -> Self {
        Self { server: Server::new(), next: 1 }
    }

    fn call(&mut self, name: &str, args: Value) -> (bool, Value) {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": name, "arguments": args } });
        let reply = self.server.handle(&msg).expect("a request gets a response");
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
}

fn model(file: &str) -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/models/hole_over_opening")
        .join(file)
        .to_string_lossy()
        .into_owned()
}

/// The declared hole: `radius` at the origin, from the top face to `floor`.
fn hole(radius: f64, floor: f64, through: bool) -> Value {
    json!([{ "xy": [0.0, 0.0], "radius": radius, "entry_z": 0.0, "floor_z": floor, "through": through, "stepped": false }])
}

/// The part, its own stock, a 10 mm end mill boring the declared hole to
/// 11.8 mm and a 12 mm drill in the same hole, both to the hole's own floor
/// or, with `bottom`, to that plane. Returns the `verify` reply.
fn verdict(file: &str, holes: &Value, bottom: Option<f64>) -> Value {
    let mut c = Client::new();
    c.ok("import_model", json!({ "path": model(file), "name": "part" }));
    c.ok("set_stock", json!({ "from_model": "part" }));
    c.ok("add_tool", json!({ "name": "MILL", "holder": "none", "definition": {
        "kind": "end_mill", "diameter": 10.0, "flutes": 3, "flute_len": 15.0, "shank_d": 10.0, "shank_len": 30.0,
        "rpm": 12000.0, "feed": 2400.0, "corner_r": 0.0, "nose_radius": 0.0, "tip_angle": 0.0, "width": 0.0, "pitch": 0.0,
        "holder_d": 40.0, "holder_len": 30.0, "material_group": "aluminum" } }));
    c.ok("add_tool", json!({ "name": "DRILL 12", "holder": "none", "definition": {
        "kind": "drill", "diameter": 12.0, "tip_angle": 118.0, "flute_len": 60.0, "shank_d": 12.0, "shank_len": 20.0,
        "rpm": 1800.0, "feed": 320.0, "corner_r": 0.0, "nose_radius": 0.0, "width": 0.0, "pitch": 0.0,
        "holder_d": 40.0, "holder_len": 30.0, "material_group": "aluminum" } }));
    let mut bore = json!({ "helical": true, "stepdown": 1.0, "stock_to_leave": 0.1, "holes": holes });
    let mut drill = json!({ "cycle": "drill", "holes": holes });
    if let Some(z) = bottom {
        bore["bottom_z"] = json!({ "reference": "fixed", "offset": z });
        drill["bottom_z"] = json!({ "reference": "fixed", "offset": z });
    }
    c.ok("add_operation", json!({ "kind": "bore", "name": "BORE", "tool": "MILL", "source": "part", "params": bore }));
    c.ok("add_operation", json!({ "kind": "drill", "name": "DRILL", "tool": "DRILL 12", "source": "part", "params": drill }));
    c.ok("generate", json!({ "name": "BORE" }));
    c.ok("generate", json!({ "name": "DRILL" }));
    c.ok("verify", json!({}))
}

/// The blocking findings of `op` that say "move N cuts past the finish surface".
fn gouges(v: &Value, op: &str) -> usize {
    v["findings"].as_array().map_or(0, |f| {
        f.iter()
            .filter(|w| {
                w["op"] == json!(op)
                    && w["kind"] == json!("gouge")
                    && w["blocks_post"] == json!(true)
                    && w["message"].as_str().is_some_and(|m| m.ends_with("cuts past the finish surface"))
            })
            .count()
    })
}

#[test]
fn a_hole_over_a_lower_opening_is_bored_and_drilled_without_a_gouge() {
    let v = verdict("blind_over_lower_hole.step", &hole(6.0, -6.0, false), None);
    assert_eq!(gouges(&v, "BORE"), 0, "the bore fits the hole: {v}");
    assert_eq!(gouges(&v, "DRILL"), 0, "the drill fits the hole: {v}");
    assert_eq!(v["findings"], json!([]), "{v}");
    assert_eq!(v["ok"], json!(true), "{v}");
}

#[test]
fn a_flat_that_stands_inside_the_declared_hole_still_holds_the_post() {
    // The model's hole is the 12 mm circle less the segment past x = 4;
    // the declared hole is the whole circle, so both tools cut the flat.
    // 20 mm deep is within both tools' reach and deep enough to cut it.
    let v = verdict("d_bore_through.step", &hole(6.0, -80.0, true), Some(-20.0));
    assert!(gouges(&v, "BORE") > 0, "the bore cuts the flat: {v}");
    assert!(gouges(&v, "DRILL") > 0, "the drill cuts the flat: {v}");
    assert_eq!(v["ok"], json!(false), "{v}");
}

#[test]
fn a_model_hole_narrower_than_the_declared_one_keeps_the_opening_under_it() {
    // The same block as the first test, the hole declared at 13 mm over
    // the model's 12. The model's own wall stands inside the declared
    // circle, so the loop of the lens under the floor is kept
    // (`hole_openings::stands_in`) and the 12 mm drill is held, as it was
    // before #5189. The bore to 12.8 mm cuts that wall, so only the
    // drill tells whether the guard kept the loop: without it the loop
    // is dropped and the drill posts.
    let v = verdict("blind_over_lower_hole.step", &hole(6.5, -6.0, false), None);
    assert!(gouges(&v, "DRILL") > 0, "the lens under a hole the model does not fill holds the drill: {v}");
    assert_eq!(v["ok"], json!(false), "{v}");
}
