//! #8281 review round 7 pins: every command that puts or copies an origin
//! onto a point of the stock box stores the anchor, so the origin follows
//! a later stock change and the answer names it. The Setups page's and
//! MCP `place_setup_origin`'s "from stock box" (corner and centre), a
//! setup copied with `datum_from` (the copy follows its own stock, the
//! source stays), and the sheet job's zero (each corner word and Z zero).
//! Provenance: our own fixtures over our own WCS, setup and stock commands.
//!
//! Gate map (#8281): covers app::commands::set_wcs (moved_for_setup,
//! BoxPoint::cell), app::commands::setup (CreateSetup's copied anchor),
//! app::commands::sheet_job (SetSheetJob's anchor), app::sheet_job
//! (zero_cell), app::mcp (place_setup_origin, add_setup, set_sheet_job).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::commands::{BoxPoint, CreateSetup, History, ImportModel, OriginAt, SetSheetJob, SetStock, SetWcsOrigin};
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::mcp::Server;
use camcraft_app::schema::Location;
use camcraft_app::sheet_job::{SheetCorner, SheetJob, SheetZero, zero_cell};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use camcraft_app::{model, setup, wcs_stock_anchor};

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

fn refused(server: &mut Server, name: &str, args: Value) -> String {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = server.handle(&msg).expect("a response");
    assert_eq!(reply["result"]["isError"], json!(true), "{name} was taken: {reply}");
    reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned()
}

/// The WCS origin of setup `name` (`None`: the first row) from `get_job`.
fn origin_of(server: &mut Server, name: Option<&str>) -> [f64; 3] {
    let job = call(server, "get_job", json!({}));
    let rows = job["setups"].as_array().cloned().unwrap_or_default();
    let row = match name {
        Some(n) => rows.iter().find(|r| r["name"] == n).cloned(),
        None => rows.first().cloned(),
    }
    .unwrap_or_else(|| panic!("no setup {name:?}: {job}"));
    let wcs = &row["wcs"];
    let at = wcs["origin"].as_array().or_else(|| wcs["position"].as_array()).unwrap_or_else(|| panic!("origin? {row}"));
    let v: Vec<f64> = at.iter().filter_map(Value::as_f64).collect();
    [v[0], v[1], v[2]]
}

/// The origin of a setup's WCS in a world (`None`: the active one).
fn wcs_at(world: &World, name: Option<&str>) -> [f64; 3] {
    let e = setup::wcs_entity(world, name).expect("a placed WCS");
    let p = model::transform_of(world, &e).expect("placed").pos;
    [p.x, p.y, p.z]
}

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), rot: IDENTITY_Q }
}

fn boxed(dx: f64, dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx, dy, dz }
}

/// The reviewer's document as a world: stock 64 x 64 x 34 at (30, 30, -2),
/// one declared setup `A`.
fn probe_world() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, boxed(64.0, 64.0, 34.0), at(30.0, 30.0, -2.0)).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, Some("A"), None).expect("setup"));
    (world, h)
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
}

/// The reviewer's document: stock 64 x 64 x 34 at (30, 30, -2) (box
/// X -2..62, Y -2..62, Z -2..32), one declared setup.
fn probe_doc() -> Server {
    let mut s = server();
    call(&mut s, "set_stock", json!({ "box": { "dx": 64.0, "dy": 64.0, "dz": 34.0 }, "origin": [30.0, 30.0, -2.0] }));
    call(&mut s, "add_setup", json!({ "name": "A" }));
    s
}

const GROWN: fn() -> Value = || json!({ "box": { "dx": 120.0, "dy": 64.0, "dz": 50.0 }, "origin": [30.0, 30.0, -2.0] });

/// BLOCKER 1, the reviewer's MCP probe: `place_setup_origin` from the stock
/// box stores the anchor for the corner and the centre, so the origin goes
/// to the same point of the 120 x 64 x 50 box and `set_stock` names it.
#[test]
fn place_setup_origin_from_the_stock_box_follows_the_stock_corner_and_centre() {
    for (point, before, after) in [
        ("corner", [-2.0, -2.0, -2.0], [-30.0, -2.0, -2.0]),
        ("centre", [30.0, 30.0, 15.0], [30.0, 30.0, 23.0]),
    ] {
        let mut s = probe_doc();
        call(&mut s, "place_setup_origin", json!({ "source": "stock_box", "point": point }));
        assert!(near(origin_of(&mut s, None), before), "{point}: {:?}", origin_of(&mut s, None));
        let out = call(&mut s, "set_stock", GROWN());
        assert!(near(origin_of(&mut s, None), after), "{point}: the origin follows: {:?}", origin_of(&mut s, None));
        assert_eq!(out["origins_moved"], json!(["G54"]), "{point}: the answer names it: {out}");
        // One undo puts the box and the origin back together.
        call(&mut s, "undo", json!({}));
        assert!(near(origin_of(&mut s, None), before), "{point}: undo: {:?}", origin_of(&mut s, None));
    }
}

/// BLOCKER 1, the refusal "already holds that origin": an origin already
/// on the stock corner with no anchor (typed there) still takes the
/// placement, which stores the anchor; the same placement again is refused.
#[test]
fn an_origin_on_the_corner_without_an_anchor_still_gets_one() {
    let mut s = probe_doc();
    let set = call(&mut s, "set_wcs", json!({ "origin": [-2.0, -2.0, -2.0] }));
    assert_eq!(set["stock_anchor"], Value::Null, "a typed origin is fixed: {set}");
    call(&mut s, "place_setup_origin", json!({ "source": "stock_box", "point": "corner" }));
    let text = refused(&mut s, "place_setup_origin", json!({ "source": "stock_box", "point": "corner" }));
    assert!(text.ends_with("setup 'A' already holds that origin"), "{text}");
    let out = call(&mut s, "set_stock", GROWN());
    assert_eq!(out["origins_moved"], json!(["G54"]), "{out}");
}

/// BLOCKER 1 at the command: the page and the tool build the same
/// `SetWcsOrigin::moved_for_setup`; a model-box placement stays fixed.
#[test]
fn moved_for_setup_anchors_only_a_stock_box_point() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("Block", cube(Point3::ZERO, Point3::new(60.0, 40.0, 30.0))));
    h.execute(&world, SetStock::new(&world, boxed(64.0, 44.0, 34.0), at(30.0, 20.0, -2.0)).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, Some("A"), None).expect("setup"));
    let model_box = SetWcsOrigin::moved_for_setup(&world, "A", &OriginAt::ModelBox(BoxPoint::Corner)).expect("model box");
    h.execute(&world, model_box);
    assert!(wcs_stock_anchor::of_setup(&world, None).is_none(), "a model-box point is fixed");
    let stock_box = SetWcsOrigin::moved_for_setup(&world, "A", &OriginAt::StockBox(BoxPoint::Centre)).expect("stock box");
    assert_eq!(stock_box.location().pos, Point3::new(30.0, 20.0, 15.0));
    h.execute(&world, stock_box);
    assert_eq!(wcs_stock_anchor::of_setup(&world, None).map(|a| a.cell), Some([1, 1, 1]));
    h.undo(&world);
    assert!(wcs_stock_anchor::of_setup(&world, None).is_none(), "undo takes the anchor back off");
    h.redo(&world);
    assert_eq!(wcs_stock_anchor::of_setup(&world, None).map(|a| a.cell), Some([1, 1, 1]), "redo lands it again");
}

/// BLOCKER 2, the reviewer's probe: B copied from A with `datum_from` keeps
/// the anchor, on its OWN stock. B's stock change carries B and names it;
/// A does not move. A's own stock change carries A and not B.
#[test]
fn a_datum_copy_follows_its_own_stock_and_the_source_stays() {
    let mut s = probe_doc();
    call(&mut s, "set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    let a_before = origin_of(&mut s, Some("A"));
    assert!(near(a_before, [-2.0, -2.0, 32.0]), "{a_before:?}");
    call(&mut s, "add_setup", json!({ "name": "B", "datum_from": "A" }));
    assert!(near(origin_of(&mut s, Some("B")), a_before), "the copy starts on the same corner");

    let out = call(&mut s, "set_stock", GROWN());
    assert!(near(origin_of(&mut s, Some("B")), [-30.0, -2.0, 48.0]), "B follows: {:?}", origin_of(&mut s, Some("B")));
    assert_eq!(out["origins_moved"].as_array().map(Vec::len), Some(1), "only B is named: {out}");
    assert!(near(origin_of(&mut s, Some("A")), a_before), "A does not move: {:?}", origin_of(&mut s, Some("A")));

    call(&mut s, "activate_setup", json!({ "name": "A" }));
    let out = call(&mut s, "set_stock", json!({ "box": { "dx": 64.0, "dy": 80.0, "dz": 34.0 }, "origin": [30.0, 30.0, -2.0] }));
    assert!(near(origin_of(&mut s, Some("A")), [-2.0, -10.0, 32.0]), "A follows its own: {:?}", origin_of(&mut s, Some("A")));
    assert!(near(origin_of(&mut s, Some("B")), [-30.0, -2.0, 48.0]), "B stays: {:?}", origin_of(&mut s, Some("B")));
    assert_eq!(out["origins_moved"], json!(["G54"]), "{out}");
}

/// BLOCKER 2 at the command: the copy's anchor names the COPIED stock
/// (`B/Stock`), not A's; undo of the copy removes B with its anchor; redo
/// brings the anchor back on B's stock, so B still follows and A stays.
#[test]
fn a_datum_copy_anchors_on_the_copied_stock_through_undo_and_redo() {
    let (world, mut h) = probe_world();
    h.execute(&world, SetWcsOrigin::on_stock_point(&world, Some("A"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    h.execute(&world, CreateSetup::new(&world, Some("B"), Some("A")).expect("copy"));
    let anchor = wcs_stock_anchor::of_setup(&world, Some("B")).expect("the copy keeps the anchor");
    assert_eq!((anchor.stock.as_str(), anchor.cell), ("B/Stock", [0, 0, 2]), "on the copied stock, not A's");
    assert_eq!(wcs_stock_anchor::of_setup(&world, Some("A")).map(|a| a.stock), Some("Stock".to_owned()), "A keeps its own");
    h.undo(&world);
    assert!(!setup::exists(&world, "B"), "undo removes the copy");
    assert!(model::find_by_name(&world, "B/WCS").is_none(), "and its WCS");
    h.redo(&world);
    let anchor = wcs_stock_anchor::of_setup(&world, Some("B")).expect("redo lands the anchor");
    assert_eq!((anchor.stock.as_str(), anchor.cell), ("B/Stock", [0, 0, 2]));
    let a_before = wcs_at(&world, Some("A"));
    h.execute(&world, SetStock::new(&world, boxed(120.0, 64.0, 50.0), at(30.0, 30.0, -2.0)).expect("grow B"));
    assert!(near(wcs_at(&world, Some("B")), [-30.0, -2.0, 48.0]), "B follows after redo: {:?}", wcs_at(&world, Some("B")));
    assert!(near(wcs_at(&world, Some("A")), a_before), "A stays: {:?}", wcs_at(&world, Some("A")));
}

/// BLOCKER 2: an anchored source origin that something moved off its
/// point (the anchor is still on the WCS) is copied as a fixed point, so a
/// later change of the copy's stock never moves it.
#[test]
fn a_datum_copy_of_an_origin_off_its_point_stays_fixed() {
    let (world, mut h) = probe_world();
    h.execute(&world, SetWcsOrigin::on_stock_point(&world, Some("A"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    let e = setup::wcs_entity(&world, Some("A")).expect("A's WCS");
    model::set_transform(&world, &e, at(3.0, 4.0, 5.0));
    assert!(wcs_stock_anchor::of_setup(&world, Some("A")).is_some(), "precondition: A still holds the anchor");
    h.execute(&world, CreateSetup::new(&world, Some("B"), Some("A")).expect("copy"));
    assert!(wcs_stock_anchor::of_setup(&world, Some("B")).is_none(), "the copy is fixed");
    h.execute(&world, SetStock::new(&world, boxed(120.0, 64.0, 50.0), at(30.0, 30.0, -2.0)).expect("grow B"));
    assert!(near(wcs_at(&world, Some("B")), [3.0, 4.0, 5.0]), "B stays: {:?}", wcs_at(&world, Some("B")));
}

/// BLOCKER 2: a source origin with no anchor is copied as a fixed point.
#[test]
fn a_datum_copy_of_a_fixed_origin_stays_fixed() {
    let mut s = probe_doc();
    call(&mut s, "set_wcs", json!({ "origin": [5.0, 6.0, 7.0] }));
    call(&mut s, "add_setup", json!({ "name": "B", "datum_from": "A" }));
    let out = call(&mut s, "set_stock", GROWN());
    assert!(near(origin_of(&mut s, Some("B")), [5.0, 6.0, 7.0]));
    assert!(out.get("origins_moved").is_none(), "{out}");
}

/// SHOULD-FIX, the reviewer's probe: the sheet job's zero (front left, on
/// the top) is a stored anchor, so a 120 x 80 x 12 sheet carries it from
/// X-50 to X-60 and `set_stock` names it.
#[test]
fn the_sheet_job_zero_follows_the_stock() {
    let mut s = server();
    call(&mut s, "add_setup", json!({}));
    let set = call(&mut s, "set_sheet_job", json!({ "length": 100.0, "width": 80.0, "thickness": 12.0, "z_zero": "top", "allowance": 0.3 }));
    assert_eq!(set["wcs_origin"], json!([-50.0, -40.0, 12.0]), "{set}");
    let out = call(&mut s, "set_stock", json!({ "box": { "dx": 120.0, "dy": 80.0, "dz": 12.0 } }));
    assert!(near(origin_of(&mut s, None), [-60.0, -40.0, 12.0]), "{:?}", origin_of(&mut s, None));
    assert_eq!(out["origins_moved"], json!(["G54"]), "{out}");
    // Undo the stock change: the origin goes back with the box.
    call(&mut s, "undo", json!({}));
    assert!(near(origin_of(&mut s, None), [-50.0, -40.0, 12.0]), "{:?}", origin_of(&mut s, None));
}

/// SHOULD-FIX at the command: each corner word and each Z zero names the
/// cell its zero is on, the sheet job's origin is exactly on that point of
/// its new box, and one undo of the job takes the anchor off again.
#[test]
fn each_sheet_zero_is_on_its_cell() {
    let corners = [
        (SheetCorner::FrontLeft, [0, 0]),
        (SheetCorner::FrontRight, [2, 0]),
        (SheetCorner::BackLeft, [0, 2]),
        (SheetCorner::BackRight, [2, 2]),
        (SheetCorner::Centre, [1, 1]),
    ];
    for (xy_zero, [cx, cy]) in corners {
        for (z_zero, cz) in [(SheetZero::Top, 2), (SheetZero::Spoilboard, 0)] {
            let job = SheetJob { length: 100.0, width: 80.0, thickness: 12.0, z_zero, xy_zero, allowance: 0.3, clamp_clearance: 0.0 };
            assert_eq!(zero_cell(&job), [cx, cy, cz], "{xy_zero:?} {z_zero:?}");
            let (world, mut h) = probe_world();
            h.execute(&world, SetSheetJob::new(&world, job).expect("sheet job"));
            let anchor = wcs_stock_anchor::of_setup(&world, None).expect("anchored");
            assert_eq!((anchor.stock.as_str(), anchor.cell), ("Stock", [cx, cy, cz]), "{xy_zero:?} {z_zero:?}");
            let o = wcs_at(&world, None);
            assert!(wcs_stock_anchor::holds(&world, &setup::wcs_entity_name(&world, None), &anchor, o), "{xy_zero:?} {z_zero:?}: the origin is on its point: {o:?}");
            h.undo(&world);
            assert!(wcs_stock_anchor::of_setup(&world, None).is_none(), "{xy_zero:?} {z_zero:?}: undo takes it off");
        }
    }
}
