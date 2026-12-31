//! #8281 review pins: the paths besides `SetStock` that touch an origin
//! anchored on a stock point. A placement that keeps the origin on its
//! point keeps the anchor (a turn); a part move, a part alignment and a
//! re-import that move the stock carry the origin in the same undo step;
//! the undo of a delete brings the anchor back; `face_to_size` keeps the
//! program Z the user typed; a stock change of one stock never moves an
//! origin anchored on another; a file cell index above 2 is refused.
//! Provenance: our own fixtures over our own WCS and stock commands.
//!
//! Gate map (#8281): covers app::commands::set_wcs (SetWcsOrigin),
//! app::commands::wcs_follow_stock, app::commands::move_model (MoveModel),
//! app::commands::setup_align (AlignPartToSetup), app::commands::update_model
//! (UpdateModel), app::commands::setup_delete (DeleteSetup),
//! app::commands::delete_entity (DeleteEntity), app::commands::face_to_size
//! (FaceToSize), app::project (stock_anchor), app::mcp (the tools/call
//! dispatch's origins_moved), app::wcs_origin_watch (OriginWatch).
//! Lane shape (M4.4): all tests here run in seconds.

use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use camcraft_app::commands::{
    AlignPartToSetup, CreateSetup, DeleteEntity, History, ImportModel, MoveModel, SetStock, SetWcsOrigin, UpdateModel,
};
use camcraft_app::geometry::{IDENTITY_Q, Point3, cube};
use camcraft_app::mcp::Server;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use camcraft_app::{model, project, setup, wcs_stock_anchor};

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

/// The WCS origin of setup `name` (`None`: the first row) from `get_job`.
fn job_origin(server: &mut Server, name: Option<&str>) -> [f64; 3] {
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

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
}

fn at(x: f64, y: f64, z: f64) -> Location {
    Location { pos: Point3::new(x, y, z), rot: IDENTITY_Q }
}

fn boxed(dx: f64, dy: f64, dz: f64) -> StockShape {
    StockShape::Box { dx, dy, dz }
}

/// The WCS origin of a setup (`None`: the active one).
fn wcs_at(world: &World, setup: Option<&str>) -> [f64; 3] {
    let e = setup::wcs_entity(world, setup).expect("a placed WCS");
    let p = model::transform_of(world, &e).expect("placed").pos;
    [p.x, p.y, p.z]
}

/// Point `cell` of a setup's stock box (`None`: the active setup).
fn stock_point(world: &World, setup: Option<&str>, cell: [u8; 3]) -> [f64; 3] {
    wcs_stock_anchor::point(&model::stock_world_aabb_for(world, setup).expect("a stock box"), cell)
}

/// A one-part document: a 60 x 40 x 30 block in a 64 x 44 x 34 box,
/// G54 on the box's SW top corner.
fn one_part() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("Block", cube(Point3::ZERO, Point3::new(60.0, 40.0, 30.0))));
    h.execute(&world, SetStock::new(&world, boxed(64.0, 44.0, 34.0), at(30.0, 20.0, -2.0)).expect("stock"));
    h.execute(&world, SetWcsOrigin::on_stock_point(&world, None, [0, 0, 2], IDENTITY_Q).expect("corner"));
    (world, h)
}

/// B1 (probe P1): a turn at the same point (the Origin page's turn, the
/// angle fields' Apply, MCP `set_wcs` with the corner as `origin`) keeps
/// the anchor, so a later stock change still moves the origin. A placement
/// off the point still ends it.
#[test]
fn a_turn_on_the_anchored_point_keeps_the_anchor() {
    let (world, mut h) = one_part();
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let corner = wcs_at(&world, None);
    let turned = Location { pos: Point3::new(corner[0], corner[1], corner[2]), rot: [0.0, 0.0, s, s] };
    h.execute(&world, SetWcsOrigin::new(&world, turned).expect("turn"));
    assert_eq!(wcs_stock_anchor::of_setup(&world, None).map(|a| a.cell), Some([0, 0, 2]), "the turn keeps the anchor");
    h.execute(&world, SetStock::new(&world, boxed(120.0, 44.0, 50.0), at(30.0, 20.0, -2.0)).expect("grow"));
    assert!(near(wcs_at(&world, None), stock_point(&world, None, [0, 0, 2])), "the turned origin follows: {:?}", wcs_at(&world, None));
    h.execute(&world, SetWcsOrigin::new(&world, at(1.0, 2.0, 3.0)).expect("typed"));
    assert!(wcs_stock_anchor::of_setup(&world, None).is_none(), "a placement off the point ends the anchor");
}

/// S2 (probe P2): a part move that carries the stock of a one-part
/// document carries the anchored origin too, in the same undo step.
#[test]
fn a_part_move_that_carries_the_stock_carries_the_origin() {
    let (world, mut h) = one_part();
    let before = wcs_at(&world, None);
    let mv = MoveModel::new(&world, "Block", at(10.0, 0.0, 0.0)).expect("move");
    assert_eq!(mv.following_stock().collect::<Vec<_>>(), vec!["Stock"], "the stock goes with the part");
    h.execute(&world, mv);
    assert!(near(wcs_at(&world, None), stock_point(&world, None, [0, 0, 2])), "on the moved corner: {:?}", wcs_at(&world, None));
    assert!(near(wcs_at(&world, None), [before[0] + 10.0, before[1], before[2]]), "10 mm along X");
    assert!(h.undo(&world), "one undo step");
    assert!(near(wcs_at(&world, None), before), "undo returns the origin with the stock");
}

/// S2: a part alignment that re-fits the setup's stock carries the
/// origin anchored on that stock, in the same undo step.
#[test]
fn a_part_alignment_that_moves_the_stock_carries_the_origin() {
    let (world, mut h) = one_part();
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    h.execute(&world, SetWcsOrigin::on_stock_point(&world, Some("Setup1"), [0, 0, 2], IDENTITY_Q).expect("corner"));
    let before = wcs_at(&world, Some("Setup1"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [0.0, 0.0, 90.0]).expect("turn the part"));
    let corner = stock_point(&world, Some("Setup1"), [0, 0, 2]);
    assert!(!near(corner, before), "the turn re-fits the box: {corner:?}");
    assert!(near(wcs_at(&world, Some("Setup1")), corner), "on the new corner: {:?} vs {corner:?}", wcs_at(&world, Some("Setup1")));
    assert!(h.undo(&world), "one undo step");
    assert!(near(wcs_at(&world, Some("Setup1")), before), "undo returns the origin");
}

/// S2: a re-import that rewrites a from-model stock carries the origin
/// anchored on it, in the same undo step.
#[test]
fn a_reimport_that_rewrites_a_from_model_stock_carries_the_origin() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("P", cube(Point3::ZERO, Point3::new(50.0, 30.0, 10.0))));
    h.execute(&world, SetStock::new(&world, StockShape::FromModel { source: "P".into() }, Location::default()).expect("stock from P"));
    h.execute(&world, SetWcsOrigin::on_stock_point(&world, None, [2, 2, 2], IDENTITY_Q).expect("max corner"));
    assert!(near(wcs_at(&world, None), [50.0, 30.0, 10.0]));
    h.execute(&world, UpdateModel::new(&world, "P", cube(Point3::ZERO, Point3::new(80.0, 30.0, 12.0))).expect("re-import"));
    assert!(near(wcs_at(&world, None), [80.0, 30.0, 12.0]), "on the new max corner: {:?}", wcs_at(&world, None));
    assert!(h.undo(&world), "one undo step");
    assert!(near(wcs_at(&world, None), [50.0, 30.0, 10.0]), "undo returns the origin");
}

/// S3 (probe P4): delete a setup whose WCS is anchored, undo: the anchor
/// comes back, so a later stock change still moves the origin.
#[test]
fn the_undo_of_a_setup_delete_keeps_the_anchor() {
    let mut s = server();
    call(&mut s, "set_stock", json!({ "box": { "dx": 64.0, "dy": 64.0, "dz": 34.0 }, "origin": [30.0, 30.0, -2.0] }));
    call(&mut s, "add_setup", json!({}));
    let first = call(&mut s, "get_job", json!({}))["setups"][0]["name"].as_str().expect("first").to_owned();
    call(&mut s, "add_setup", json!({ "name": "B" }));
    call(&mut s, "set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 20.0 }, "origin": [200.0, 0.0, 0.0] }));
    call(&mut s, "set_wcs", json!({ "stock_point": { "x": "max", "y": "max", "z": "max" } }));
    call(&mut s, "activate_setup", json!({ "name": first }));
    call(&mut s, "delete_setup", json!({ "name": "B" }));
    call(&mut s, "undo", json!({}));
    call(&mut s, "activate_setup", json!({ "name": "B" }));
    call(&mut s, "set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 30.0 }, "origin": [200.0, 0.0, 0.0] }));
    assert!(near(job_origin(&mut s, Some("B")), [230.0, 20.0, 30.0]), "B follows after delete + undo: {:?}", job_origin(&mut s, Some("B")));
}

/// S3: the undo of a delete of the WCS entity itself brings the anchor back.
#[test]
fn the_undo_of_a_wcs_delete_keeps_the_anchor() {
    let (world, mut h) = one_part();
    h.execute(&world, DeleteEntity::new(&world, "G54").expect("delete G54"));
    assert!(h.undo(&world));
    assert_eq!(wcs_stock_anchor::of_setup(&world, None).map(|a| a.cell), Some([0, 0, 2]), "the anchor comes back");
}

/// S4 (probe P6): `face_to_size` with a new, taller stock while G54 is on
/// the stock top: the program posts the final Z the user typed (the origin
/// stays where it was, so program Z keeps its meaning), and the answer
/// names the origin it fixed.
#[test]
fn face_to_size_with_a_new_stock_keeps_the_typed_program_z() {
    let mut s = server();
    call(&mut s, "add_tool", json!({ "catalog": "EM-1000-4FL" }));
    call(&mut s, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    call(&mut s, "set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    let o0 = job_origin(&mut s, None);
    let out = call(&mut s, "face_to_size", json!({
        "stock": { "dx": 80.0, "dy": 60.0, "dz": 22.0 },
        "top_z": 1.0, "final_z": -1.0, "stepdown": 0.5, "stepover": 6.0,
        "tool": "EM-1000-4FL", "feed": 900.0, "plunge_feed": 250.0,
    }));
    assert!(near(job_origin(&mut s, None), o0), "the origin stays: {:?} was {o0:?}", job_origin(&mut s, None));
    assert_eq!(out["origins_fixed"], json!(["G54"]), "the answer names the origin it fixed: {out}");
    assert!(out.get("origins_moved").is_none(), "nothing carried: {out}");
    let g = call(&mut s, "generate", json!({}));
    assert_eq!(g["generated"][0]["status"], json!("ok"), "{g}");
    let mut path = std::env::temp_dir();
    path.push(format!("camcraft-8281-face-{}.nc", std::process::id()));
    call(&mut s, "post", json!({ "output": path.display().to_string(), "post": "Fanuc" }));
    let nc = std::fs::read_to_string(&path).expect("nc");
    let _ = std::fs::remove_file(&path);
    let lowest = nc
        .split_whitespace()
        .filter_map(|w| w.strip_prefix('Z').and_then(|v| v.parse::<f64>().ok()))
        .fold(f64::INFINITY, f64::min);
    assert!((lowest + 1.0).abs() < 1e-6, "the deepest posted Z is the typed final Z -1: {lowest}");
}

/// R3 SF1: an agent's set_stock and an XY-only face_to_size that carry
/// an anchored origin name it in origins_moved, as the status line does.
#[test]
fn the_answers_name_the_origins_they_carried() {
    let mut s = server();
    call(&mut s, "add_tool", json!({ "catalog": "EM-1000-4FL" }));
    call(&mut s, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    call(&mut s, "set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    let o0 = job_origin(&mut s, None);
    let out = call(&mut s, "set_stock", json!({ "box": { "dx": 90.0, "dy": 60.0, "dz": 20.0 } }));
    assert!(!near(job_origin(&mut s, None), o0), "the stock carried G54 (precondition)");
    assert_eq!(out["origins_moved"], json!(["G54"]), "{out}");
    let o1 = job_origin(&mut s, None);
    let out = call(&mut s, "face_to_size", json!({
        "stock": { "dx": 100.0, "dy": 60.0, "dz": 20.0 },
        "top_z": 0.0, "final_z": -1.0, "stepdown": 0.5, "stepover": 6.0,
        "tool": "EM-1000-4FL", "feed": 900.0, "plunge_feed": 250.0,
    }));
    assert!(!near(job_origin(&mut s, None), o1), "the XY-only box carried G54 (precondition)");
    assert_eq!((out["origins_moved"].clone(), out["origins_fixed"].clone()), (json!(["G54"]), json!([])), "{out}");
    let out = call(&mut s, "set_stock", json!({ "box": { "dx": 100.0, "dy": 60.0, "dz": 20.0 } }));
    assert!(out.get("origins_moved").is_none(), "an unchanged box carries nothing: {out}");
}

/// NIT (mutation O2): a stock change of one stock leaves an origin
/// anchored on another stock, also when the origin sits on the same
/// point of both boxes.
#[test]
fn a_stock_change_moves_only_origins_anchored_on_that_stock() {
    let mut s = server();
    let same = json!({ "box": { "dx": 64.0, "dy": 64.0, "dz": 34.0 }, "origin": [30.0, 30.0, -2.0] });
    call(&mut s, "set_stock", same.clone());
    call(&mut s, "add_setup", json!({}));
    let first = call(&mut s, "get_job", json!({}))["setups"][0]["name"].as_str().expect("first").to_owned();
    call(&mut s, "set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    call(&mut s, "add_setup", json!({ "name": "B" }));
    call(&mut s, "set_stock", same);
    let a0 = job_origin(&mut s, Some(&first));
    call(&mut s, "set_stock", json!({ "box": { "dx": 120.0, "dy": 64.0, "dz": 50.0 }, "origin": [30.0, 30.0, -2.0] }));
    assert!(near(job_origin(&mut s, Some(&first)), a0), "the first setup's origin stays: {:?}", job_origin(&mut s, Some(&first)));
}

/// NIT (mutation O3): a file whose stock anchor holds an index above 2
/// is refused by name.
#[test]
fn a_file_anchor_index_above_two_is_refused() {
    let (world, _h) = one_part();
    let mut path = std::env::temp_dir();
    path.push(format!("camcraft-8281-cell-{}.json", std::process::id()));
    project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read back");
    let _ = std::fs::remove_file(&path);
    let mut doc: Value = serde_json::from_str(&text).expect("json");
    let row = doc["entities"].as_array_mut().and_then(|e| e.iter_mut().find(|e| e["name"] == "G54")).expect("G54 row");
    row["stock_anchor"]["cell"] = json!([0, 3, 2]);
    let err = project::open(&new_world(), &serde_json::to_string(&doc).expect("json")).expect_err("corrupt");
    assert!(err.to_string().contains("index above 2"), "named: {err}");
}

/// R4 BLOCKER 1 (probe A6): the answers of undo and redo name the origin
/// the step carried, as every tool's answer does (one key in the dispatch).
#[test]
fn undo_and_redo_answers_name_the_origins_they_carried() {
    let mut s = server();
    call(&mut s, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    call(&mut s, "set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    let o0 = job_origin(&mut s, None);
    let out = call(&mut s, "set_stock", json!({ "box": { "dx": 90.0, "dy": 70.0, "dz": 20.0 } }));
    let o1 = job_origin(&mut s, None);
    assert!(!near(o1, o0), "the stock carried G54 (precondition)");
    assert_eq!(out["origins_moved"], json!(["G54"]), "{out}");
    let u = call(&mut s, "undo", json!({}));
    assert!(near(job_origin(&mut s, None), o0), "undo returns G54");
    assert_eq!((u["undone"].clone(), u["origins_moved"].clone()), (json!(true), json!(["G54"])), "{u}");
    let r = call(&mut s, "redo", json!({}));
    assert!(near(job_origin(&mut s, None), o1), "redo carries G54 again");
    assert_eq!((r["redone"].clone(), r["origins_moved"].clone()), (json!(true), json!(["G54"])), "{r}");
    let u = call(&mut s, "add_tool", json!({ "catalog": "EM-1000-4FL" }));
    assert!(u.get("origins_moved").is_none(), "a call that carried nothing has no key: {u}");
}

/// R4 BLOCKER 1: an agent's part turn (`turn_part`, which re-fits the
/// setup's stock) names the origin anchored on it.
#[test]
fn an_agent_part_turn_names_the_origin_it_carried() {
    let mut s = server();
    let dir = temp_dir("turn");
    let path = dir.join("block.stl");
    write_box(&path, [60.0, 40.0, 30.0]);
    call(&mut s, "import_model", json!({ "path": path.display().to_string(), "name": "Block" }));
    call(&mut s, "add_setup", json!({}));
    call(&mut s, "fit_stock", json!({}));
    call(&mut s, "set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    let o0 = job_origin(&mut s, None);
    let setup = call(&mut s, "get_job", json!({}))["setups"][0]["name"].as_str().expect("setup").to_owned();
    let out = call(&mut s, "turn_part", json!({ "setup": setup, "deg": [0.0, 0.0, 90.0] }));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!near(job_origin(&mut s, None), o0), "the turn re-fit the stock and carried G54 (precondition)");
    assert_eq!(out["origins_moved"], json!(["G54"]), "{out}");
}

/// R4 BLOCKER 1: an agent's `import_model` under a name already used
/// updates the model; a from-model stock re-fits, and the answer names
/// the origin anchored on it.
#[test]
fn an_agent_reimport_by_name_names_the_origin_it_carried() {
    let mut s = server();
    let dir = temp_dir("reimport");
    let (first, second) = (dir.join("p1.stl"), dir.join("p2.stl"));
    write_box(&first, [50.0, 30.0, 10.0]);
    write_box(&second, [80.0, 30.0, 12.0]);
    call(&mut s, "import_model", json!({ "path": first.display().to_string(), "name": "P" }));
    call(&mut s, "set_stock", json!({ "from_model": "P" }));
    call(&mut s, "set_wcs", json!({ "stock_point": { "x": "max", "y": "max", "z": "max" } }));
    assert!(near(job_origin(&mut s, None), [50.0, 30.0, 10.0]), "{:?}", job_origin(&mut s, None));
    let out = call(&mut s, "import_model", json!({ "path": second.display().to_string(), "name": "P" }));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(near(job_origin(&mut s, None), [80.0, 30.0, 12.0]), "on the new max corner: {:?}", job_origin(&mut s, None));
    assert_eq!(out["origins_moved"], json!(["G54"]), "{out}");
}

/// An open that replaces the document names no origin of the old one,
/// even when a G54 anchored on a stock of the same name sits elsewhere.
#[test]
fn opening_another_document_names_no_carried_origin() {
    let dir = temp_dir("open");
    let saved = dir.join("other.cc");
    let mut s = server();
    call(&mut s, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    call(&mut s, "set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    call(&mut s, "save_project", json!({ "path": saved.display().to_string() }));
    let mut s = server();
    call(&mut s, "set_stock", json!({ "box": { "dx": 90.0, "dy": 70.0, "dz": 30.0 } }));
    call(&mut s, "set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } }));
    let o0 = job_origin(&mut s, None);
    let out = call(&mut s, "open_project", json!({ "path": saved.display().to_string() }));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!near(job_origin(&mut s, None), o0), "the opened G54 sits elsewhere (precondition)");
    assert!(out.get("origins_moved").is_none(), "{out}");
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("camcraft-8281-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp dir");
    p
}

/// An ASCII STL of a box from the origin to `size`.
fn write_box(path: &std::path::Path, size: [f64; 3]) {
    let mesh = cube(Point3::ZERO, Point3::new(size[0], size[1], size[2]));
    let mut text = String::from("solid part\n");
    for t in mesh.facets.iter() {
        text.push_str(" facet normal 0 0 0\n  outer loop\n");
        for p in [t.a, t.b, t.c] {
            text.push_str(&format!("   vertex {} {} {}\n", p.x, p.y, p.z));
        }
        text.push_str("  endloop\n endfacet\n");
    }
    text.push_str("endsolid part\n");
    std::fs::write(path, text).expect("write stl");
}
