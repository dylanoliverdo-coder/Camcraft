//! #3484: a setup moves to a new place in the program through the MCP
//! tool `reorder_setup` (the `ReorderSetup` command). The move writes the
//! stored order of the setups between the two places, undoes, survives
//! save and load, reaches the post, renumbers a file without stored
//! orders, and is refused by name when a setup would post before its
//! datum source, change the setup it carries stock from, or re-home what
//! follows the first setup without naming it.
//! Provenance: our own fixture over our own commands and tools; no vendor
//! material.
//!
//! Gate map (#3484): covers app::commands::operation::setup_order
//! (ReorderSetup), app::mcp::order_tools (reorder_setup), app::setup
//! (setups, names, operation_order), app::project (order on save/load).
//! Lane shape (M4.4): all tests here run in seconds.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, History, LoadMachine, SetSetupStockSource, SetStock, SetWcsOrigin};
use camcraft_app::geometry::Point3;
use camcraft_app::mcp::Server;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup;
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const TOOL: &str = "EM-0400-2FL";

fn tmp_dir(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("camcraft-3484-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("temp dir");
    p
}

fn face() -> OpParams {
    OpParams::Face {
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
        floor_stock: 0.0,
    }
}

fn machine_and_tool(world: &World, h: &mut History) {
    h.execute(world, LoadMachine::builtin(world, "VMC 3-axis").expect("machine"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    h.execute(world, AddTool::new(world, TOOL, camcraft_app::tools::Tool { rpm: 8000.0, ..tool }).expect("tool"));
}

/// Stock, WCS and one Face operation in the active setup (or in no setup).
fn furnish(world: &World, h: &mut History, op: &str) {
    let stock = SetStock::new(world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default());
    h.execute(world, stock.expect("box"));
    let top = Location { pos: Point3::new(0.0, 0.0, 20.0), ..Location::default() };
    h.execute(world, SetWcsOrigin::new(world, top).expect("wcs"));
    h.execute(world, CreateOperation::new(world, op, TOOL, SrcRef::Stock, face()).expect("face"));
}

/// Setup1 (FaceFirst), Front_A90 (datum from Setup1, FaceSecond), Back
/// (FaceThird), Last (FaceFourth), created in that order: stored orders
/// 0..3. Each operation is made while its own setup is active.
fn four_setups(world: &World, h: &mut History) {
    machine_and_tool(world, h);
    for (name, from, op) in [
        ("Setup1", None, "FaceFirst"),
        ("Front_A90", Some("Setup1"), "FaceSecond"),
        ("Back", None, "FaceThird"),
        ("Last", None, "FaceFourth"),
    ] {
        h.execute(world, CreateSetup::new(world, Some(name), from).expect("setup"));
        furnish(world, h, op);
    }
}

fn call_raw(server: &mut Server, name: &str, args: Value) -> Value {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    server.handle(&msg).expect("a response")
}

fn call(server: &mut Server, name: &str, args: Value) -> Value {
    let reply = call_raw(server, name, args);
    assert!(reply["result"]["isError"] != json!(true), "{name} refused: {reply}");
    reply["result"]["structuredContent"].clone()
}

/// The error text of a refused call.
fn refused(server: &mut Server, name: &str, args: Value) -> String {
    let reply = call_raw(server, name, args);
    assert_eq!(reply["result"]["isError"], json!(true), "{name} must be refused: {reply}");
    reply["result"]["content"].to_string()
}

fn job_setups(server: &mut Server) -> Vec<String> {
    let job = call(server, "get_job", json!({}));
    job["setups"].as_array().cloned().unwrap_or_default().iter().filter_map(|s| s["name"].as_str().map(str::to_owned)).collect()
}

/// Save through MCP and read the file back into a fresh world.
fn saved_world(server: &mut Server, path: &Path) -> (World, String) {
    call(server, "save_project", json!({ "path": path.display().to_string(), "overwrite": true }));
    let text = std::fs::read_to_string(path).expect("saved");
    let world = new_world();
    camcraft_app::project::open(&world, &text).expect("reopen");
    (world, text)
}

fn orders(world: &World, names: &[&str]) -> Vec<Option<u32>> {
    names.iter().map(|n| setup::def_of(world, n).and_then(|d| d.order)).collect()
}

fn open_server(path: &Path) -> Server {
    let mut server = Server::new();
    call(&mut server, "open_project", json!({ "path": path.display().to_string() }));
    server
}

fn four_setup_file(dir: &Path) -> PathBuf {
    let world = new_world();
    let mut h = History::default();
    four_setups(&world, &mut h);
    let path = dir.join("four.ccam");
    camcraft_app::project::save(&world, &path).expect("save");
    path
}

const ALL: [&str; 4] = ["Setup1", "Front_A90", "Back", "Last"];

#[test]
fn reorder_setup_moves_writes_the_range_undoes_and_survives_save_and_load() {
    let dir = tmp_dir("move");
    let path = four_setup_file(&dir);
    // Last holds 7 (a setup deleted in between, say): a value that a
    // renumbering would not give back.
    rewrite_orders(&path, false, |n| {
        Some(match n {
            "Setup1" => 0,
            "Front_A90" => 1,
            "Back" => 2,
            _ => 7,
        })
    });
    let mut server = open_server(&path);
    let (w, _) = saved_world(&mut server, &dir.join("before.ccam"));
    assert_eq!(orders(&w, &ALL), [Some(0), Some(1), Some(2), Some(7)]);

    let moved = call(&mut server, "reorder_setup", json!({ "name": "Back", "position": 1 }));
    assert_eq!(moved["setups"], json!(["Back", "Setup1", "Front_A90", "Last"]), "{moved}");
    assert_eq!(job_setups(&mut server), ["Back", "Setup1", "Front_A90", "Last"]);
    let (w, _) = saved_world(&mut server, &dir.join("moved.ccam"));
    // The moved setup and the setups between the two places; Last, outside
    // the range, keeps its own value.
    assert_eq!(orders(&w, &ALL), [Some(1), Some(2), Some(0), Some(7)]);

    call(&mut server, "undo", json!({}));
    assert_eq!(job_setups(&mut server), ALL);
    let (w, _) = saved_world(&mut server, &dir.join("undone.ccam"));
    assert_eq!(orders(&w, &ALL), [Some(0), Some(1), Some(2), Some(7)]);

    call(&mut server, "redo", json!({}));
    let path = dir.join("redone.ccam");
    saved_world(&mut server, &path);
    let mut reopened = open_server(&path);
    assert_eq!(job_setups(&mut reopened), ["Back", "Setup1", "Front_A90", "Last"]);
    let (w, _) = saved_world(&mut reopened, &dir.join("again.ccam"));
    assert_eq!(orders(&w, &ALL), [Some(1), Some(2), Some(0), Some(7)]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reorder_setup_reaches_the_post() {
    let dir = tmp_dir("post");
    let mut server = open_server(&four_setup_file(&dir));
    call(&mut server, "reorder_setup", json!({ "name": "Back", "position": 1 }));
    call(&mut server, "generate", json!({}));
    let out = dir.join("job.nc");
    let r = call(&mut server, "post", json!({ "output": out.display().to_string() }));
    let text: String = r["files"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|f| std::fs::read_to_string(f.as_str().expect("a path")).expect("written"))
        .collect();
    let at = |op: &str| text.find(op).unwrap_or_else(|| panic!("{op} is posted:\n{text}"));
    assert!(at("FaceThird") < at("FaceFirst"), "Back posts first:\n{text}");
    assert!(at("FaceFirst") < at("FaceSecond"), "then Setup1, then Front_A90:\n{text}");
    assert!(at("FaceSecond") < at("FaceFourth"), "Last posts last:\n{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The fixture file rewritten: each setup record's `order` key set by
/// `order` (removed for `None`), and, with `drop_active`, no stored
/// active setup.
fn rewrite_orders(path: &Path, drop_active: bool, order: impl Fn(&str) -> Option<u32>) {
    let mut file: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("read")).expect("json");
    let mut seen = 0;
    for e in file["entities"].as_array_mut().expect("entities") {
        let name = e["name"].as_str().unwrap_or_default().to_owned();
        if let Some(s) = e.get_mut("setup").and_then(Value::as_object_mut) {
            seen += 1;
            match order(&name) {
                Some(o) => s.insert("order".into(), json!(o)),
                None => s.remove("order"),
            };
        }
    }
    assert_eq!(seen, 4, "four setup records");
    let top = file.as_object_mut().expect("object");
    if drop_active {
        assert!(top.remove("active_setup").is_some(), "the fixture stores an active setup");
    }
    std::fs::write(path, serde_json::to_string(&file).expect("text")).expect("write");
}

fn renumber_case(tag: &str, order: impl Fn(&str) -> Option<u32>, start: [&str; 4], before: [Option<u32>; 4]) {
    let dir = tmp_dir(tag);
    let path = four_setup_file(&dir);
    rewrite_orders(&path, true, order);
    let mut server = open_server(&path);
    assert_eq!(job_setups(&mut server), start);
    let active = |s: &mut Server| call(s, "get_selection", json!({}))["active_setup"].clone();
    assert_eq!(active(&mut server), json!(start[0]));

    let moved = call(&mut server, "reorder_setup", json!({ "name": "Setup1", "position": 1 }));
    let after = ["Setup1", "Back", "Front_A90", "Last"];
    assert_eq!(moved["setups"], json!(after), "{moved}");
    // The active setup the user saw does not move with the first setup.
    assert_eq!(active(&mut server), json!(start[0]));
    let (w, text) = saved_world(&mut server, &dir.join("moved.ccam"));
    let want: Vec<Option<u32>> = ALL.iter().map(|n| after.iter().position(|a| a == n).and_then(|i| u32::try_from(i).ok())).collect();
    assert_eq!(orders(&w, &ALL), want);
    let file: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(file["active_setup"], json!(start[0]));

    call(&mut server, "undo", json!({}));
    assert_eq!(job_setups(&mut server), start);
    let (w, text) = saved_world(&mut server, &dir.join("undone.ccam"));
    assert_eq!(orders(&w, &ALL), before);
    let file: Value = serde_json::from_str(&text).expect("json");
    assert!(file.get("active_setup").is_none_or(Value::is_null), "no stored active setup again: {}", file["active_setup"]);

    call(&mut server, "redo", json!({}));
    let path = dir.join("redone.ccam");
    saved_world(&mut server, &path);
    let mut reopened = open_server(&path);
    assert_eq!(job_setups(&mut reopened), after);
    let (w, _) = saved_world(&mut reopened, &dir.join("again.ccam"));
    assert_eq!(orders(&w, &ALL), want);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reorder_setup_renumbers_a_file_without_stored_orders() {
    // Name order; Front_A90 already stands before its datum source Setup1
    // (a legacy file) - the move that puts Setup1 first is not refused.
    renumber_case("none", |_| None, ["Back", "Front_A90", "Last", "Setup1"], [None; 4]);
    // Two tied values: the tie sorts by name.
    let tied = |n: &str| match n {
        "Setup1" | "Back" => Some(0),
        "Front_A90" => Some(1),
        _ => Some(2),
    };
    renumber_case("tied", tied, ["Back", "Setup1", "Front_A90", "Last"], [Some(0), Some(1), Some(0), Some(2)]);
}

#[test]
fn reorder_setup_refuses_a_setup_before_its_datum_source() {
    let dir = tmp_dir("datum");
    let mut server = open_server(&four_setup_file(&dir));
    let (_, before) = saved_world(&mut server, &dir.join("before.ccam"));
    for (name, position) in [("Front_A90", 1), ("Setup1", 3)] {
        let why = refused(&mut server, "reorder_setup", json!({ "name": name, "position": position }));
        for word in ["Setup1", "Front_A90", "datum"] {
            assert!(why.contains(word), "{name} to {position}: {why}");
        }
    }
    for (name, position) in [("Back", json!(0)), ("Back", json!(5)), ("Back", json!(3)), ("Nope", json!(1))] {
        refused(&mut server, "reorder_setup", json!({ "name": name, "position": position }));
    }
    let (_, after) = saved_world(&mut server, &dir.join("after.ccam"));
    assert_eq!(after, before, "a refusal changes nothing");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reorder_setup_refuses_breaking_a_stock_carry() {
    let dir = tmp_dir("carry");
    let world = new_world();
    let mut h = History::default();
    four_setups(&world, &mut h);
    h.execute(&world, SetSetupStockSource::new(&world, "Back", StockSource::FromPrevious).expect("carry"));
    let path = dir.join("carry.ccam");
    camcraft_app::project::save(&world, &path).expect("save");
    let mut server = open_server(&path);
    let (_, before) = saved_world(&mut server, &dir.join("before.ccam"));
    for (name, position) in [("Back", 1), ("Front_A90", 3)] {
        let why = refused(&mut server, "reorder_setup", json!({ "name": name, "position": position }));
        for word in ["Back", "Front_A90", "stock"] {
            assert!(why.contains(word), "{name} to {position}: {why}");
        }
    }
    let (_, after) = saved_world(&mut server, &dir.join("after.ccam"));
    assert_eq!(after, before, "a refusal changes nothing");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reorder_setup_refuses_a_new_first_while_something_follows_the_first_implicitly() {
    let dir = tmp_dir("implicit");
    let world = new_world();
    let mut h = History::default();
    machine_and_tool(&world, &mut h);
    // Made while no setup exists: it declares none.
    furnish(&world, &mut h, "Implicit");
    for (name, op) in [("Setup1", None), ("Second", Some("FaceSecond")), ("Third", Some("FaceThird"))] {
        h.execute(&world, CreateSetup::new(&world, Some(name), None).expect("setup"));
        if let Some(op) = op {
            furnish(&world, &mut h, op);
        }
    }
    let path = dir.join("implicit.ccam");
    camcraft_app::project::save(&world, &path).expect("save");
    let file: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("json");
    let implicit = file["entities"].as_array().expect("entities").iter().find(|e| e["name"] == json!("Implicit")).cloned().expect("op");
    assert!(implicit["operation"].get("setup").is_none_or(Value::is_null), "it names no setup: {implicit}");

    let mut server = open_server(&path);
    let why = refused(&mut server, "reorder_setup", json!({ "name": "Second", "position": 1 }));
    assert!(why.contains("Implicit") && why.contains("Setup1"), "{why}");
    let moved = call(&mut server, "reorder_setup", json!({ "name": "Third", "position": 2 }));
    assert_eq!(moved["setups"], json!(["Setup1", "Third", "Second"]), "{moved}");
    let _ = std::fs::remove_dir_all(&dir);
}
