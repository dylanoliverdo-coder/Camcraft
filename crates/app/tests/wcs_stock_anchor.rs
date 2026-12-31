//! #8281: a WCS origin placed on a point of the stock box follows that
//! point when the stock changes, in the same undo step; a typed origin
//! stays where it is.
//! Provenance: our own fixtures over our own WCS and stock commands.
//!
//! Gate map (#8281): covers app::wcs_stock_anchor, app::commands::set_wcs
//! (SetWcsOrigin), app::commands::set_stock (SetStock), app::project,
//! app::mcp::setup_tools (set_wcs), app::mcp::stock_tools (set_stock), and
//! the carried follow scope of app::commands::setup_align (AlignPartToSetup).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::commands::{History, SetStock, SetWcsOrigin};
use camcraft_app::geometry::{IDENTITY_Q, Point3};
use camcraft_app::mcp::Server;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use camcraft_app::{model, project, wcs_stock_anchor};

fn server() -> Server {
    let mut s = Server::new();
    let init = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
    s.handle(&init).expect("initialize");
    s
}

fn call(server: &mut Server, name: &str, args: Value) -> Value {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = server.handle(&msg).expect("a response");
    let result = &reply["result"];
    assert!(result["isError"] != json!(true), "{name} refused: {}", result["content"][0]["text"]);
    result["structuredContent"].clone()
}

fn origin(server: &mut Server) -> [f64; 3] {
    let job = call(server, "get_job", json!({}));
    let wcs = job["setups"].as_array().and_then(|s| s.first()).map(|s| s["wcs"].clone()).expect("a setup row");
    let at = wcs["origin"].as_array().or_else(|| wcs["position"].as_array()).expect("the WCS origin");
    let v: Vec<f64> = at.iter().filter_map(Value::as_f64).collect();
    [v[0], v[1], v[2]]
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
}

/// The issue's steps through MCP: G54 on the top front-left corner of a
/// 64 x 64 x 34 box, then the box grows to 120 mm about its centre. The
/// origin goes to the new corner, and one undo puts both back.
#[test]
fn an_origin_on_a_stock_corner_follows_a_larger_stock_in_one_undo_step() {
    let mut s = server();
    call(&mut s, "set_stock", json!({ "box": { "dx": 64.0, "dy": 64.0, "dz": 34.0 }, "origin": [30.0, 30.0, -2.0] }));
    call(&mut s, "set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    assert!(near(origin(&mut s), [-2.0, -2.0, 32.0]), "on the corner: {:?}", origin(&mut s));

    call(&mut s, "set_stock", json!({ "box": { "dx": 120.0, "dy": 64.0, "dz": 50.0 }, "origin": [30.0, 30.0, -2.0] }));
    assert!(
        near(origin(&mut s), [-30.0, -2.0, 48.0]),
        "the origin stays on the top front-left corner of the new stock: {:?}",
        origin(&mut s)
    );

    call(&mut s, "undo", json!({}));
    assert!(near(origin(&mut s), [-2.0, -2.0, 32.0]), "one undo returns stock and origin: {:?}", origin(&mut s));
}

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), rot: IDENTITY_Q }
}

fn boxed(dx: f64, dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx, dy, dz }
}

fn g54(world: &World) -> [f64; 3] {
    let e = model::find_by_name(world, "G54").expect("G54");
    let p = model::transform_of(world, &e).expect("placed").pos;
    [p.x, p.y, p.z]
}

fn stock_point(world: &World, cell: [u8; 3]) -> [f64; 3] {
    wcs_stock_anchor::point(&model::stock_world_aabb(world).expect("a stock box"), cell)
}

fn block() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, boxed(64.0, 64.0, 34.0), at(30.0, 30.0, -2.0)).expect("stock"));
    (world, h)
}

/// Done means 1: on each of the 27 points, a change of the size, the place
/// and the shape of the stock keeps the origin on the same point, and each
/// change is one undo step with its origin move.
#[test]
fn each_of_the_27_points_follows_size_place_and_shape_in_one_undo_step() {
    for i in 0..27u8 {
        let cell = [i % 3, (i / 3) % 3, i / 9];
        let (world, mut h) = block();
        h.execute(&world, SetWcsOrigin::on_stock_point(&world, None, cell, IDENTITY_Q).expect("on the stock"));
        let first = stock_point(&world, cell);
        assert!(near(g54(&world), first), "{cell:?}: placed on the point");
        for (what, shape, loc) in [
            ("size", boxed(120.0, 80.0, 50.0), at(30.0, 30.0, -2.0)),
            ("place", boxed(120.0, 80.0, 50.0), at(-10.0, 5.0, -7.0)),
            ("shape", StockShape::Cylinder { diameter: 90.0, height: 40.0 }, at(-10.0, 5.0, -7.0)),
        ] {
            let before = g54(&world);
            h.execute(&world, SetStock::new(&world, shape, loc).expect("stock change"));
            assert!(near(g54(&world), stock_point(&world, cell)), "{cell:?} after the {what} change: {:?}", g54(&world));
            assert!(h.undo(&world), "one undo step");
            assert!(near(g54(&world), before), "{cell:?}: undo of the {what} change returns the origin");
            assert!(h.redo(&world));
        }
        assert_eq!(wcs_stock_anchor::of_setup(&world, None).map(|a| a.cell), Some(cell), "the anchor stays");
    }
}

/// Done means 2: a typed origin does not move, also when it was on a
/// stock point before (the typed placement ends the anchor).
#[test]
fn a_typed_origin_stays_where_it_is() {
    let (world, mut h) = block();
    h.execute(&world, SetWcsOrigin::on_stock_point(&world, None, [0, 0, 2], IDENTITY_Q).expect("on the corner"));
    h.execute(&world, SetWcsOrigin::new(&world, at(5.0, 6.0, 7.0)).expect("typed"));
    assert!(wcs_stock_anchor::of_setup(&world, None).is_none(), "a typed origin has no anchor");
    h.execute(&world, SetStock::new(&world, boxed(120.0, 64.0, 50.0), at(30.0, 30.0, -2.0)).expect("grow"));
    assert!(near(g54(&world), [5.0, 6.0, 7.0]), "the typed origin stays: {:?}", g54(&world));
    assert!(h.undo(&world) && h.undo(&world), "undo the stock and the typed origin");
    assert_eq!(wcs_stock_anchor::of_setup(&world, None).map(|a| a.cell), Some([0, 0, 2]), "undo brings the anchor back");
}

fn saved(world: &World, tag: &str) -> String {
    let mut path = std::env::temp_dir();
    path.push(format!("camcraft-wcsanchor-{tag}-{}.json", std::process::id()));
    project::save(world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read back");
    let _ = std::fs::remove_file(&path);
    text
}

/// Done means 3: save and load keep the anchor; an older file (no key)
/// opens with no anchor and the same origin; an anchor on a row that is
/// not a WCS is a corrupt file.
#[test]
fn the_project_file_keeps_the_anchor_and_an_old_file_opens_with_a_fixed_origin() {
    let (world, mut h) = block();
    h.execute(&world, SetWcsOrigin::on_stock_point(&world, None, [0, 0, 2], IDENTITY_Q).expect("on the corner"));
    let text = saved(&world, "keep");
    let doc: Value = serde_json::from_str(&text).expect("json");
    let row = doc["entities"].as_array().and_then(|e| e.iter().find(|e| e["name"] == "G54")).expect("G54 row");
    assert_eq!(row["stock_anchor"]["cell"], json!([0, 0, 2]));

    let fresh = new_world();
    project::open(&fresh, &text).expect("opens");
    let mut h2 = History::default();
    h2.execute(&fresh, SetStock::new(&fresh, boxed(120.0, 64.0, 50.0), at(30.0, 30.0, -2.0)).expect("grow"));
    assert!(near(g54(&fresh), [-30.0, -2.0, 48.0]), "the loaded anchor follows: {:?}", g54(&fresh));

    let mut old = doc.clone();
    for row in old["entities"].as_array_mut().into_iter().flatten() {
        if let Some(o) = row.as_object_mut() {
            o.remove("stock_anchor");
        }
    }
    let fresh = new_world();
    project::open(&fresh, &serde_json::to_string(&old).expect("json")).expect("an older file opens");
    assert!(wcs_stock_anchor::of_setup(&fresh, None).is_none(), "no key, no anchor");
    assert!(near(g54(&fresh), [-2.0, -2.0, 32.0]), "the same origin");

    let mut bad = doc;
    let other = bad["entities"].as_array_mut().and_then(|r| r.iter_mut().find(|e| e["name"] != "G54")).expect("another row");
    let name = other["name"].as_str().unwrap_or_default().to_owned();
    other["stock_anchor"] = json!({ "stock": "Stock", "cell": [0, 0, 2] });
    let err = project::open(&new_world(), &serde_json::to_string(&bad).expect("json")).expect_err("corrupt");
    assert!(err.to_string().contains(&format!("'{name}' records a stock anchor but is not a WCS")), "named: {err}");

    let (plain, _h) = block();
    assert!(!saved(&plain, "plain").contains("stock_anchor"), "no anchor, no key");
}

/// An offset stock point through MCP is fixed: only a bare point anchors.
#[test]
fn an_offset_stock_point_is_a_fixed_origin() {
    let mut s = server();
    call(&mut s, "set_stock", json!({ "box": { "dx": 64.0, "dy": 64.0, "dz": 34.0 }, "origin": [30.0, 30.0, -2.0] }));
    let out = call(&mut s, "set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" }, "offset": [1.0, 0.0, 0.0] }));
    assert_eq!(out["stock_anchor"], Value::Null, "{out}");
    call(&mut s, "set_stock", json!({ "box": { "dx": 120.0, "dy": 64.0, "dz": 34.0 }, "origin": [30.0, 30.0, -2.0] }));
    assert!(near(origin(&mut s), [-1.0, -2.0, 32.0]), "the offset origin stays: {:?}", origin(&mut s));
}

/// An origin that a raw write moved off its anchored point is no longer
/// on the corner: a stock change leaves it where it is (the status line
/// says so, `wcs_anchor_z_tests`).
#[test]
fn an_origin_moved_off_its_point_does_not_follow() {
    let (world, mut h) = block();
    h.execute(&world, SetWcsOrigin::on_stock_point(&world, None, [0, 0, 2], IDENTITY_Q).expect("on the corner"));
    let e = model::find_by_name(&world, "G54").expect("G54");
    model::set_transform(&world, &e, at(3.0, 4.0, 5.0));
    h.execute(&world, SetStock::new(&world, boxed(120.0, 64.0, 50.0), at(30.0, 30.0, -2.0)).expect("grow"));
    assert!(near(g54(&world), [3.0, 4.0, 5.0]), "the moved origin stays: {:?}", g54(&world));
}

/// #8438: a setup that takes over an earlier setup's stock reads its
/// corners from the carried material (corrected here to 18 mm while its
/// own copied block is still 20 mm). An origin placed on such a corner,
/// by cell or by the Setups page's "From stock box", lands on the
/// material and is not anchored; a setup on its own stock still anchors.
#[test]
fn a_carried_stock_corner_is_placed_on_the_material_and_not_anchored() {
    use camcraft_app::commands::{ActivateSetup, BoxPoint, CreateSetup, OriginAt, SetSetupStockSource};
    let xyz = |p: Point3| [p.x, p.y, p.z];
    let world = new_world();
    let mut h = History::default();
    let at = Location { pos: Point3::new(50.0, 30.0, 0.0), ..Location::default() };
    let block = |dz| StockShape::Box { dx: 100.0, dy: 60.0, dz };
    h.execute(&world, SetStock::new(&world, block(20.0), at).expect("stock 20"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    let carry = camcraft_app::setup_stock::StockSource::FromPrevious;
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", carry).expect("from previous"));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup1")).expect("Setup1"));
    h.execute(&world, SetStock::new(&world, block(18.0), at).expect("stock 18"));

    let top = SetWcsOrigin::on_stock_point(&world, Some("Setup2"), [0, 0, 2], IDENTITY_Q).expect("top corner");
    assert!(near(xyz(top.location().pos), [0.0, 0.0, 18.0]), "the carried top, not the copied 20 mm: {:?}", top.location());
    h.execute(&world, top);
    assert_eq!(wcs_stock_anchor::of_setup(&world, Some("Setup2")), None, "a carried corner is a fixed origin");
    let page = SetWcsOrigin::moved_for_setup(&world, "Setup2", &OriginAt::StockBox(BoxPoint::Centre)).expect("centre");
    assert!(near(xyz(page.location().pos), [50.0, 30.0, 9.0]), "the carried centre: {:?}", page.location());
    h.execute(&world, page);
    assert_eq!(wcs_stock_anchor::of_setup(&world, Some("Setup2")), None, "the page's carried point is fixed too");

    h.execute(&world, SetWcsOrigin::on_stock_point(&world, Some("Setup1"), [0, 0, 2], IDENTITY_Q).expect("own corner"));
    assert_eq!(wcs_stock_anchor::of_setup(&world, Some("Setup1")).map(|a| a.cell), Some([0, 0, 2]), "own stock anchors");
}

/// #8281 (the review of `9de7720758`): the carried follow law on the
/// align path. A setup linked relative to another (#316) is carried by
/// its parent's alignment change, and its own stock re-fits with it. An
/// origin anchored on that stock moves to the same point of the re-fitted
/// box, in the same undo step. The test fails when the carried setups
/// leave the follow scope of `AlignPartToSetup`: the origin stays.
#[test]
fn a_linked_setup_s_anchored_origin_follows_the_re_fitted_stock_of_a_turn() {
    use camcraft_app::commands::{AlignPartToSetup, CreateSetup, ImportModel, SetSetupRelative};
    use camcraft_app::geometry::cube;
    let world = new_world();
    let mut h = History::default();
    // One part and one stock: the carried stock follows only with a
    // single part in the document (commands::align_stock).
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(100.0, 60.0, 20.0))));
    let at = Location { pos: Point3::new(50.0, 30.0, 10.0), ..Location::default() };
    let block = |dz| StockShape::Box { dx: 100.0, dy: 60.0, dz };
    h.execute(&world, SetStock::new(&world, block(20.0), at).expect("stock 20"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetWcsOrigin::on_stock_point(&world, Some("Setup1"), [0, 0, 2], IDENTITY_Q).expect("anchored on Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    // The datum copy keeps the anchor on the copied stock; the link
    // (#316) makes Setup2 carry the alignment changes of Setup1.
    assert_eq!(wcs_stock_anchor::of_setup(&world, Some("Setup2")).map(|a| a.cell), Some([0, 0, 2]), "the datum copy keeps the anchor");
    let link = SetSetupRelative::link(&world, "Setup2", "Setup1", [0.0, 0.0, 0.0]).expect("link");
    h.execute(&world, link);
    let origin = |w: &World| {
        let e = camcraft_app::setup::wcs_entity(w, Some("Setup2")).expect("the setup's WCS");
        let loc = model::transform_of(w, &e).expect("placed");
        [loc.pos.x, loc.pos.y, loc.pos.z]
    };
    let before = origin(&world);
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [90.0, 0.0, 90.0]).expect("part turn"));
    let after = origin(&world);
    assert!(!near(before, after), "the linked setup's anchored origin follows the re-fitted stock: {before:?} vs {after:?}");
    assert!(h.undo(&world), "undo the turn");
    let undone = origin(&world);
    assert!(near(undone, before), "one undo returns the origin: {undone:?} vs {before:?}");
}
