//! #10046: adding a row for another material must not put a lowered
//! general feed back. The Drill that was refused stays refused. Editing
//! the row of the document material still moves the running numbers.
//! Editing only the stepdown of that row does not. The speed and the feed
//! load apart, and a hold to the machine's maximum is no edit of the row.
//!
//! Gate map: covers app::commands::tool (ChangeTool), app::mcp::tool_edit
//! (edit_tool), app::cutting_rows (loaded_by_edit), app::operation::feed_rating
//! (the post clause), app::posting.
//! Provenance: the issue's drill sequence on this file's synthetic plate;
//! no vendor material.

use camcraft_app::commands::{
    AddTool, ChangeTool, CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SelectPost, SetStock,
    SetWorkMaterial,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::Machine;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::project;
use camcraft_app::schema::{Location, PostRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, posting};
use serde_json::{json, Value};

use super::Client;

fn drill() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("catalog drill")
}

fn steel() -> CuttingRow {
    CuttingRow::plain(Some(WorkMaterial::MildSteel), 2000.0, 115.0)
}

fn stainless() -> CuttingRow {
    CuttingRow::plain(Some(WorkMaterial::Stainless304), 584.0, 29.0)
}

/// The issue's drill, running feed already lowered to 80, path still at
/// the operation's 115. No other material row yet.
fn lowered_to_80(dir: &std::path::Path) -> Client {
    let mut c = super::setup(dir);
    let def = project::tool_to_json(&Tool { rpm: 2000.0, feed: 115.0, cutting: vec![steel()], ..drill() });
    c.ok("edit_tool", json!({ "name": "DR-0600", "patch": {
        "rpm": 2000.0, "feed": 115.0, "cutting_data": def["cutting_data"].clone()
    }}));
    c.ok("set_work_material", json!({ "material": "mild_steel" }));
    c.ok("edit_tool", json!({ "name": "DR-0600", "patch": { "feed": 80.0 } }));
    c.ok("generate", json!({}));
    c
}

fn cutting_patch(rows: Vec<CuttingRow>) -> Value {
    let def = project::tool_to_json(&Tool { cutting: rows, ..drill() });
    json!({ "cutting_data": def["cutting_data"].clone() })
}

fn plate_mesh() -> Mesh {
    let facets = super::plate()
        .into_iter()
        .map(|t| {
            let p = |i: usize| Point3::new(t[i][0], t[i][1], t[i][2]);
            Triangle::new(p(0), p(1), p(2))
        })
        .collect();
    Mesh::from_facets(facets)
}

fn tool_of(world: &flecs_ecs::prelude::World) -> Tool {
    model::find_by_name(world, "DR-0600").and_then(|e| model::tool_of(world, &e)).expect("DR-0600")
}

fn drill_params() -> OpParams {
    OpParams::Drill {
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(super::TOP),
        bottom_z: None,
        cycle: CycleChoice::Auto,
        peck: 0.0,
        dwell: 0.0,
        feed: 115.0,
        plunge_feed: 115.0,
        holes: vec![Hole {
            xy: Point2::new(0.0, 0.0),
            radius: super::R,
            entry_z: super::TOP,
            floor_z: 0.0,
            through: true,
            stepped: false,
        }],
        cross: Vec::new(),
        break_through: None,
        break_through_from: Default::default(),
        picks: Default::default(),
        deep_peck: None,
    }
}

/// The same document the MCP sequence posts, built through `ChangeTool`.
fn command_job() -> (flecs_ecs::prelude::World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "VMC 3-axis").expect("machine"));
    h.execute(&world, ImportModel::from_mesh("plate", plate_mesh()));
    h.execute(
        &world,
        SetStock::new(&world, StockShape::FromModel { source: "plate".into() }, Location::default()).expect("stock"),
    );
    let tool = Tool { rpm: 2000.0, feed: 115.0, cutting: vec![steel()], ..drill() };
    h.execute(&world, AddTool::new(&world, "DR-0600", tool).expect("add drill"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::MildSteel)).expect("mild steel"));
    h.execute(
        &world,
        CreateOperation::new(&world, "D", "DR-0600", SrcRef::Entity("plate".into()), drill_params()).expect("drill op"),
    );
    h.execute(&world, GenerateOperation::new(&world, "D").expect("generate"));
    let mut low = tool_of(&world);
    low.feed = 80.0;
    h.execute(&world, ChangeTool::new(&world, "DR-0600", low).expect("lower the general feed"));
    h.execute(&world, SelectPost::new(&world, PostRef::Named("Fanuc".into())).expect("Fanuc"));
    (world, h)
}

fn refusal(world: &flecs_ecs::prelude::World, tag: &str) -> Result<String, String> {
    let path = std::env::temp_dir().join(format!("camcraft-10046-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&path);
    match posting::post_setup(world, &path) {
        Err(e) => {
            assert!(!path.exists(), "a refusal writes nothing");
            Ok(e)
        }
        Ok(p) => Err(p.program),
    }
}

/// MCP `edit_tool`: a stainless row leaves the lowered feed, and the post
/// stays refused.
#[test]
fn adding_a_stainless_row_by_edit_tool_keeps_the_lowered_feed_and_the_refusal() {
    let dir = super::temp_dir("row-mcp");
    let mut c = lowered_to_80(&dir);
    let reply = c.ok("edit_tool", json!({ "name": "DR-0600", "patch": cutting_patch(vec![steel(), stainless()]) }));
    let feed = reply["definition"]["feed"].as_f64().unwrap_or(f64::NAN);
    let rpm = reply["definition"]["rpm"].as_f64().unwrap_or(f64::NAN);
    let nc = dir.join("out.nc");
    let (refused, body) = c.call("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let text = body.to_string();
    let wrote = if nc.exists() { std::fs::read_to_string(&nc).unwrap_or_default() } else { String::new() };
    assert!(
        feed == 80.0 && rpm == 2000.0 && refused && text.contains("D: feeds 115 mm/min, above the 80 mm/min") && !nc.exists(),
        "a stainless row put the general feed back: S{rpm} F{feed}; post refused={refused}: {text}\n{wrote}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// `ChangeTool` itself, not the MCP patch: the same row, the same refusal.
#[test]
fn adding_a_stainless_row_by_change_tool_keeps_the_lowered_feed_and_the_refusal() {
    let (world, mut h) = command_job();
    let before = refusal(&world, "before").expect("the lowered feed already refuses the drill");
    assert!(before.contains("D: feeds 115 mm/min, above the 80 mm/min"), "{before}");
    let mut next = tool_of(&world);
    next.cutting.push(stainless());
    h.execute(&world, ChangeTool::new(&world, "DR-0600", next).expect("add the stainless row"));
    let now = tool_of(&world);
    let after = refusal(&world, "after");
    assert!(
        now.feed == 80.0 && now.rpm == 2000.0 && after.as_ref().is_ok_and(|e| e.contains("above the 80 mm/min")),
        "ChangeTool put the general feed back: S{} F{}; post: {after:?}",
        now.rpm,
        now.feed
    );
    assert!(now.cutting.iter().any(|r| r.material == Some(WorkMaterial::Stainless304) && r.rpm == 584.0 && r.feed == 29.0));
}

/// An edit of only the stepdown of the row in force is not a feed edit.
/// The lowered general feed stays, and the refused Drill stays refused.
#[test]
fn editing_only_the_stepdown_of_the_row_in_force_keeps_the_lowered_feed() {
    let dir = super::temp_dir("row-step");
    let mut c = lowered_to_80(&dir);
    let mut row = steel();
    row.stepdown = Some(2.0);
    let reply = c.ok("edit_tool", json!({ "name": "DR-0600", "patch": cutting_patch(vec![row]) }));
    let feed = reply["definition"]["feed"].as_f64().unwrap_or(f64::NAN);
    let rpm = reply["definition"]["rpm"].as_f64().unwrap_or(f64::NAN);
    let step = reply["definition"]["cutting_data"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["material"] == "mild_steel"))
        .and_then(|r| r["stepdown"].as_f64())
        .unwrap_or(f64::NAN);
    let nc = dir.join("out.nc");
    let (refused, body) = c.call("post", json!({ "output": nc.display().to_string(), "post": "Fanuc" }));
    let text = body.to_string();
    let wrote = if nc.exists() { std::fs::read_to_string(&nc).unwrap_or_default() } else { String::new() };
    assert!(
        feed == 80.0 && rpm == 2000.0 && step == 2.0 && refused && text.contains("D: feeds 115 mm/min, above the 80 mm/min") && !nc.exists(),
        "a stepdown edit put the general feed back: S{rpm} F{feed} step {step}; post refused={refused}: {text}\n{wrote}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The row of the document material still loads into the running numbers.
#[test]
fn editing_the_document_material_row_still_moves_the_running_numbers() {
    let dir = super::temp_dir("row-doc");
    let mut c = lowered_to_80(&dir);
    let edited = CuttingRow::plain(Some(WorkMaterial::MildSteel), 1800.0, 90.0);
    let reply = c.ok("edit_tool", json!({ "name": "DR-0600", "patch": cutting_patch(vec![edited]) }));
    let feed = reply["definition"]["feed"].as_f64().unwrap_or(f64::NAN);
    let rpm = reply["definition"]["rpm"].as_f64().unwrap_or(f64::NAN);
    assert!(
        rpm == 1800.0 && feed == 90.0,
        "editing the mild-steel row left the running numbers at S{rpm} F{feed}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Land `tool` on the drill as one undo step.
fn change(world: &flecs_ecs::prelude::World, h: &mut History, tool: Tool) {
    h.execute(world, ChangeTool::new(world, "DR-0600", tool).expect("a tool edit"));
}

/// Land the table `rows`, regenerate the Drill and post it: the running
/// speed and feed, and the refusal (or the program that posted).
fn table_edit(world: &flecs_ecs::prelude::World, h: &mut History, tag: &str, rows: Vec<CuttingRow>) -> (f64, f64, Result<String, String>) {
    change(world, h, Tool { cutting: rows, ..tool_of(world) });
    h.execute(world, GenerateOperation::new(world, "D").expect("regenerate"));
    let now = tool_of(world);
    (now.rpm, now.feed, refusal(world, tag))
}

/// The speed and the feed of the row load apart: an edit of the speed alone
/// leaves the lowered feed, and the regenerated Drill stays refused.
#[test]
fn editing_only_the_speed_of_the_row_in_force_keeps_the_lowered_feed() {
    let (world, mut h) = command_job();
    let row = CuttingRow::plain(Some(WorkMaterial::MildSteel), 1800.0, 115.0);
    let (rpm, feed, post) = table_edit(&world, &mut h, "speed", vec![row]);
    assert!(
        rpm == 1800.0 && feed == 80.0 && post.as_ref().is_ok_and(|e| e.contains("above the 80 mm/min")),
        "a speed edit put the general feed back: S{rpm} F{feed}; post: {post:?}"
    );
    // Undo and redo land the same numbers.
    assert!(h.undo(&world) && h.undo(&world));
    assert_eq!((tool_of(&world).rpm, tool_of(&world).feed), (2000.0, 80.0));
    assert!(h.redo(&world));
    assert_eq!((tool_of(&world).rpm, tool_of(&world).feed), (1800.0, 80.0));
}

/// The other half: an edit of the feed alone leaves a lowered speed.
#[test]
fn editing_only_the_feed_of_the_row_in_force_keeps_the_lowered_speed() {
    let (world, mut h) = command_job();
    change(&world, &mut h, Tool { rpm: 1500.0, ..tool_of(&world) });
    let row = CuttingRow::plain(Some(WorkMaterial::MildSteel), 2000.0, 90.0);
    let (rpm, feed, _) = table_edit(&world, &mut h, "feed", vec![row]);
    assert_eq!((rpm, feed), (1500.0, 90.0), "the edited feed loads, the speed stays");
}

/// The hold to the machine's maximum is no edit of the row. A row of S60000
/// meets a machine of 12000 that was loaded later: the edit that adds a
/// stainless row holds it to S12000, and the lowered S2000 F80 stay.
#[test]
fn a_row_held_to_the_machine_by_an_edit_of_another_row_keeps_the_lowered_numbers() {
    let (world, mut h) = command_job();
    let machine = |max: f64| {
        let m = Machine { model: "HoldMill".into(), spindle_max: Some(max), ..Default::default() };
        LoadMachine::new(&world, "hold.mch".into(), Some(m)).expect("machine")
    };
    h.execute(&world, machine(80_000.0));
    let fast = CuttingRow::plain(Some(WorkMaterial::MildSteel), 60_000.0, 115.0);
    change(&world, &mut h, Tool { cutting: vec![fast], ..tool_of(&world) });
    change(&world, &mut h, Tool { rpm: 2000.0, feed: 80.0, ..tool_of(&world) });
    h.execute(&world, machine(12_000.0));
    let mut next = tool_of(&world);
    assert_eq!((next.rpm, next.feed), (2000.0, 80.0), "the lowered numbers before the edit");
    next.cutting.push(stainless());
    let cmd = ChangeTool::new(&world, "DR-0600", next).expect("add the stainless row");
    assert!(cmd.hold_note().is_some_and(|n| n.contains("held to the machine's maximum 12000")), "the hold is said");
    h.execute(&world, cmd);
    let now = tool_of(&world);
    assert_eq!((now.rpm, now.feed), (2000.0, 80.0), "the hold put the running numbers back");
    let steel = now.cutting.iter().find(|r| r.material == Some(WorkMaterial::MildSteel)).map(|r| (r.rpm, r.feed));
    assert_eq!(steel, Some((12_000.0, 115.0)), "the row itself is held");
}

/// A deleted row puts the stored `Unknown` row in force. The user typed no
/// feed, so a lowered feed does not go up. Numbers that nobody lowered
/// follow the row in force, as before.
#[test]
fn deleting_the_row_in_force_does_not_raise_a_lowered_feed() {
    let unknown = CuttingRow::plain(None, 3000.0, 200.0);
    let (world, mut h) = command_job();
    change(&world, &mut h, Tool { cutting: vec![unknown, steel()], ..tool_of(&world) });
    assert_eq!(tool_of(&world).feed, 80.0, "the lowered feed before the edit");
    let (rpm, feed, post) = table_edit(&world, &mut h, "deleted", vec![unknown]);
    assert!(
        feed == 80.0 && post.as_ref().is_ok_and(|e| e.contains("above the 80 mm/min")),
        "the deleted row put the general feed up: S{rpm} F{feed}; post: {post:?}"
    );

    let (world, mut h) = command_job();
    change(&world, &mut h, Tool { feed: 115.0, cutting: vec![unknown, steel()], ..tool_of(&world) });
    let (rpm, feed, _) = table_edit(&world, &mut h, "deleted-plain", vec![unknown]);
    assert_eq!((rpm, feed), (3000.0, 200.0), "numbers that nobody lowered follow the row in force");
}
