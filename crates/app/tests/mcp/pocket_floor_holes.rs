//! #5182: an opening through a pocket's floor is not an island. A 2D
//! Pocket on a picked floor face cuts the area its rings enclose minus
//! only the part material standing above the floor, also when nothing
//! stands there: before, a floor whose only inner rings were holes fell
//! back to reading its rings by parity, so each hole became an island. A
//! counterbore the tool fits was refused as "narrower than the tool", and
//! a slot with holes through its floor was planned around them and left
//! full-depth ribs with no message. `detect_pockets` counts as islands
//! only the inner rings with material standing above the floor; the
//! openings are listed as `holes`. A real boss is still an island.
//!
//! Gate map (#5182): covers app::operation (area, selection),
//! app::recognize, app::mcp (pockets).

use crate::pocket_support::{height_field, write_stl};
use camcraft_app::mcp::Server;

use serde_json::{json, Value};
use std::path::PathBuf;

#[path = "pocket_top_below_island.rs"]
mod top_below_island;

struct Client {
    server: Server,
    next: i64,
}

impl Client {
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

fn tmp_dir(tag: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("camcraft-pocket-floor-holes-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp dir");
    p
}

/// `mesh` imported as "part", the stock a box fitted to it with
/// `top` mm on top only, and the catalog tool `tool`.
fn job(tag: &str, mesh: &camcraft_app::geometry::Mesh, top: f64, tool: &str) -> (Client, PathBuf) {
    let dir = tmp_dir(tag);
    let stl = dir.join("part.stl");
    write_stl(mesh, &stl);
    let mut c = Client { server: Server::new(), next: 1 };
    c.ok("import_model", json!({ "path": stl.display().to_string() }));
    c.ok("fit_stock", json!({ "sides": [0.0, 0.0, 0.0, 0.0, 0.0, top] }));
    c.ok("add_tool", json!({ "catalog": tool }));
    (c, dir)
}

/// The feature whose floor is at `z`, with its index.
fn floor_at(c: &mut Client, z: f64) -> (usize, Value) {
    let got = c.ok("detect_pockets", json!({ "model": "part" }));
    let features = got["features"].as_array().cloned().unwrap_or_default();
    features.into_iter().enumerate().find(|(_, f)| f["floor_z"] == json!(z)).unwrap_or_else(|| panic!("no floor at z {z}: {got}"))
}

/// A 30 x 30 x 10 plate with a 10.4 mm square counterbore 4 mm deep
/// (floor z 6) over a 6.4 mm square hole through the plate.
fn counterbored_plate() -> camcraft_app::geometry::Mesh {
    let xs = [-15.0, -5.2, -3.2, 3.2, 5.2, 15.0];
    height_field(&xs, &xs, |i, j| match (i, j) {
        (2, 2) => 0.0,
        (1..=3, 1..=3) => 6.0,
        _ => 10.0,
    })
}

#[test]
fn a_counterbore_over_a_through_hole_is_pocketed_with_a_tool_that_fits_it() {
    let (mut c, dir) = job("cbore", &counterbored_plate(), 0.5, "EM-0600-4FL");
    let (i, f) = floor_at(&mut c, 6.0);
    assert_eq!(f["islands"], json!(0), "the through hole holds no material: {f}");
    assert_eq!(f["holes"], json!(1), "{f}");
    let made = c.ok("detect_pockets", json!({ "model": "part", "create": i, "tool": "EM-0600-4FL", "name": "P1" }));
    assert_eq!(made["created"]["kind"], json!("2D Pocket"), "{made}");
    // #9884: nobody gave its feeds, so they follow the tool.
    c.ok("edit_tool", json!({ "name": "EM-0600-4FL", "patch": { "feed": 500.0 } }));
    let runs = c.ok("get_job", json!({}))["operations"][0]["params"]["pocket"].clone();
    assert_eq!((runs["feed"].as_f64(), runs["plunge_feed"].as_f64()), (Some(500.0), Some(125.0)));
    let generated = c.ok("generate", json!({ "name": "P1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ver = c.ok("verify", json!({}));
    assert_eq!(ver["ok"], json!(true), "{ver}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An 80 x 40 x 26 block with a closed slot X 15..65, Y 12.5..27.5,
/// 13 mm deep, and two 6 x 6 mm holes through its floor.
fn slot_with_through_holes() -> camcraft_app::geometry::Mesh {
    let xs = [0.0, 15.0, 25.0, 31.0, 49.0, 55.0, 65.0, 80.0];
    let ys = [0.0, 12.5, 17.0, 23.0, 27.5, 40.0];
    height_field(&xs, &ys, |i, j| match (i, j) {
        (2 | 4, 2) => 0.0,
        (1..=5, 1..=3) => 13.0,
        _ => 26.0,
    })
}

#[test]
fn a_slot_pocket_clears_its_floor_over_the_holes_through_it() {
    let (mut c, dir) = job("slot", &slot_with_through_holes(), 0.0, "EM-1200-2FL");
    let (i, f) = floor_at(&mut c, 13.0);
    assert_eq!(f["islands"], json!(0), "{f}");
    assert_eq!(f["holes"], json!(2), "{f}");
    c.ok("detect_pockets", json!({ "model": "part", "create": i, "tool": "EM-1200-2FL", "name": "P1" }));
    c.ok("edit_operation", json!({ "name": "P1", "params": { "stepdown": 13.0, "stock_to_leave": 0.0 } }));
    let generated = c.ok("generate", json!({ "name": "P1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    // Only the four square corners of the slot (r 6, 13 deep, about
    // 400 mm3) are left, not ribs across the slot at the holes.
    let r = c.ok("render_stock", json!({}));
    let rest = r["rest"]["volume"].as_f64().expect("rest volume");
    assert!(rest < 1000.0, "rest {rest} mm3: {r}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A real boss in a pocket floor is still an island: a 40 x 40 x 20
/// block, a 24 x 24 pocket to z 8 with a 6 x 6 boss to z 14 in it.
#[test]
fn a_boss_standing_in_the_floor_is_still_an_island() {
    let xs = [-20.0, -12.0, -3.0, 3.0, 12.0, 20.0];
    let mesh = height_field(&xs, &xs, |i, j| match (i, j) {
        (2, 2) => 14.0,
        (1..=3, 1..=3) => 8.0,
        _ => 20.0,
    });
    let (mut c, dir) = job("boss", &mesh, 0.5, "EM-0600-4FL");
    let (i, f) = floor_at(&mut c, 8.0);
    assert_eq!((f["islands"].clone(), f["holes"].clone()), (json!(1), json!(0)), "{f}");
    c.ok("detect_pockets", json!({ "model": "part", "create": i, "tool": "EM-0600-4FL", "name": "P1" }));
    let generated = c.ok("generate", json!({ "name": "P1" }));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    let ver = c.ok("verify", json!({}));
    assert_eq!(ver["ok"], json!(true), "the boss is cut around, never into: {ver}");
    let _ = std::fs::remove_dir_all(&dir);
}
