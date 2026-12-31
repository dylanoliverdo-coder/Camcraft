//! #8281, the review of `a5ca811feb`: an anchor counts only while the
//! setup of its WCS reads the stock that the anchor names. A setup that
//! takes what an earlier setup leaves (`from_previous`, picked or by the
//! #317 rule) does not read its own block, so a change of that block
//! leaves its origin where it is, as before #8281. The first pin posts the
//! program: following the unread block put the tool 10 mm too deep.
//! Provenance: our own fixtures over our own WCS, setup and stock commands.
//!
//! Gate map (#8281): covers app::wcs_stock_anchor (counts, holds),
//! app::commands::wcs_follow_stock (WcsFollow), app::commands::set_wcs
//! (moved_for_setup, anchors), app::commands::setup (copied_anchor),
//! app::commands::setup_stock (the origin back on the carried block),
//! app::wcs_origin_watch (moved). The turns and links are pinned in
//! wcs_stock_anchor_holds.rs.
//! Lane shape (M4.4): all tests here run in seconds.

use std::path::PathBuf;

use camcraft_app::mcp::Server;
use serde_json::{Value, json};

/// An MCP session, as the reviewer drove it.
struct Client(Server);

impl Client {
    fn new() -> Self {
        let mut s = Server::new();
        let init = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
        s.handle(&init).expect("initialize");
        Self(s)
    }

    fn call(&mut self, name: &str, args: Value) -> Result<Value, String> {
        let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = self.0.handle(&msg).expect("a response");
        let result = &reply["result"];
        if result["isError"] == json!(true) {
            return Err(result["content"][0]["text"].as_str().unwrap_or_default().to_owned());
        }
        Ok(result["structuredContent"].clone())
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        self.call(name, args).unwrap_or_else(|why| panic!("{name} refused: {why}"))
    }

    /// The stored origin of setup `name`.
    fn origin(&mut self, name: &str) -> [f64; 3] {
        let job = self.ok("get_job", json!({}));
        let row = job["setups"].as_array().and_then(|r| r.iter().find(|r| r["name"] == name)).cloned().unwrap_or_else(|| panic!("no {name}: {job}"));
        let at = row["wcs"]["origin"].as_array().or_else(|| row["wcs"]["position"].as_array()).cloned().unwrap_or_else(|| panic!("origin? {row}"));
        let v: Vec<f64> = at.iter().filter_map(Value::as_f64).collect();
        [v[0], v[1], v[2]]
    }

    /// The lowest Z that the program writes after `G55`: setup B's cut.
    fn lowest_z_of_b(&mut self) -> Result<f64, String> {
        self.ok("generate", json!({}));
        let post = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/posts/fanuc.cps").display().to_string();
        let out = self.call("preview_post", json!({ "path": post }))?;
        let program = out["program"].as_str().unwrap_or_default().to_owned();
        let (_, b) = program.split_once("G55").unwrap_or_else(|| panic!("no G55:\n{program}"));
        Ok(b.lines()
            .filter(|l| !l.contains("G28") && !l.contains("G53"))
            .flat_map(str::split_whitespace)
            .filter_map(|w| w.strip_prefix('Z')?.parse::<f64>().ok())
            .fold(f64::INFINITY, f64::min))
    }
}

fn stock(dx: f64, dz: f64) -> Value {
    json!({ "box": { "dx": dx, "dy": 60.0, "dz": dz }, "origin": [0.0, 0.0, 0.0] })
}

/// The reviewer's steps 1 and 2: A on 80 x 60 x 20 with its origin on the
/// stock point min/min/max faces 0.5 mm; B is a `datum_from` copy at G55.
fn a_and_b() -> Client {
    let mut c = Client::new();
    c.ok("set_stock", stock(80.0, 20.0));
    c.ok("add_setup", json!({ "name": "A" }));
    c.ok("set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    c.ok("add_tool", json!({ "catalog": "EM-0800-4FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0800-4FL", "params": { "cut_z": 19.5 } }));
    c.ok("add_setup", json!({ "name": "B", "datum_from": "A" }));
    c.ok("set_work_offset", json!({ "setup": "B", "word": "G55" }));
    c
}

/// Steps 3 and 4: B takes what A leaves and faces it down to Z18.5.
fn carried() -> Client {
    let mut c = a_and_b();
    c.ok("set_setup_stock_source", json!({ "setup": "B", "source": "from_previous" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0800-4FL", "params": { "cut_z": 18.5 } }));
    c
}

#[test]
fn an_unread_block_does_not_carry_the_origin_and_the_post_keeps_its_depth() {
    for (dx, dz) in [(80.0, 20.0), (80.0, 30.0), (80.0, 12.0), (120.0, 20.0)] {
        let mut c = carried();
        let out = c.ok("set_stock", stock(dx, dz));
        assert_eq!(c.origin("B"), [-40.0, -30.0, 20.0], "{dx} x 60 x {dz}: B does not read this block");
        assert_eq!(out.get("origins_moved"), None, "{dx} x 60 x {dz}: nothing to name: {out}");
        match c.lowest_z_of_b() {
            Ok(z) => assert!(dz > 19.5 && (z + 1.5).abs() < 1e-6, "{dx} x 60 x {dz}: B cuts at Z18.5 under Z20, posted Z{z}"),
            // A block lower than the material is refused by name, on main too.
            Err(why) => assert!(dz < 19.5 && why.contains("above its top"), "{dx} x 60 x {dz}: {why}"),
        }
    }
}

/// Undo and redo of the unread block's change leave the origin alone too,
/// and the stored anchor is still there for a return to the own stock.
#[test]
fn back_on_its_own_stock_the_origin_follows_again() {
    let mut c = carried();
    c.ok("set_setup_stock_source", json!({ "setup": "B", "source": "own" }));
    let out = c.ok("set_stock", stock(80.0, 30.0));
    assert_eq!(c.origin("B"), [-40.0, -30.0, 30.0], "B reads its own block again");
    assert_eq!(out["origins_moved"], json!(["G55"]), "{out}");
    c.ok("undo", json!({}));
    assert_eq!(c.origin("B"), [-40.0, -30.0, 20.0], "one undo step");
}

/// The other order: B's block changes while B still reads it, so the origin
/// goes with it. Then B takes what A leaves: the origin goes back to the
/// block that the material is cut from, and the post is main's. Left on the
/// unread block it would cut 10 mm too deep.
#[test]
fn taking_the_carried_stock_brings_the_origin_back_onto_it() {
    let mut c = a_and_b();
    c.ok("set_stock", stock(80.0, 30.0));
    assert_eq!(c.origin("B"), [-40.0, -30.0, 30.0], "its own block");
    let out = c.ok("set_setup_stock_source", json!({ "setup": "B", "source": "from_previous" }));
    assert_eq!(c.origin("B"), [-40.0, -30.0, 20.0], "the block under the carried stock");
    assert_eq!(out["origins_moved"], json!(["G55"]), "the answer names it: {out}");
    c.ok("undo", json!({}));
    assert_eq!(c.origin("B"), [-40.0, -30.0, 30.0], "one undo step");
    c.ok("redo", json!({}));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0800-4FL", "params": { "cut_z": 18.5 } }));
    let z = c.lowest_z_of_b().expect("a program");
    assert!((z + 1.5).abs() < 1e-6, "B cuts at Z18.5 under Z20, posted Z{z}");
}

/// A block changed while B did not read it: the return to the own stock
/// moves nothing (as before #8281), and since the origin is off the point
/// of that block a later change does not carry it either.
#[test]
fn a_block_changed_while_unread_moves_nothing_on_the_return() {
    let mut c = carried();
    c.ok("set_stock", stock(80.0, 30.0));
    c.ok("set_setup_stock_source", json!({ "setup": "B", "source": "own" }));
    assert_eq!(c.origin("B"), [-40.0, -30.0, 20.0], "the source change moves no origin");
    c.ok("set_stock", stock(80.0, 40.0));
    assert_eq!(c.origin("B"), [-40.0, -30.0, 20.0], "off its point");
}

/// The Setups page's "From stock box" on the material of a carried stock,
/// where the origin already is: refused by name as before #8281, though
/// the WCS still holds the anchor of the unread block.
#[test]
fn the_same_carried_point_again_is_refused_by_name() {
    let mut c = Client::new();
    c.ok("set_stock", stock(80.0, 20.0));
    c.ok("add_setup", json!({ "name": "A" }));
    c.ok("place_setup_origin", json!({ "source": "stock_box", "point": "corner" }));
    c.ok("add_setup", json!({ "name": "B", "datum_from": "A" }));
    c.ok("set_setup_stock_source", json!({ "setup": "B", "source": "from_previous" }));
    let why = c.call("place_setup_origin", json!({ "setup": "B", "source": "stock_box", "point": "corner" })).expect_err("the same origin");
    assert!(why.contains("already holds that origin"), "{why}");
}

/// A datum copy of a setup that does not read its own block is fixed: the
/// copy's block and the material part ways the same way.
#[test]
fn a_copy_of_a_carried_setup_is_a_fixed_origin() {
    let mut c = carried();
    c.ok("add_setup", json!({ "name": "C", "datum_from": "B" }));
    c.ok("set_stock", stock(80.0, 30.0));
    assert_eq!(c.origin("C"), [-40.0, -30.0, 20.0], "as before #8281");
}
