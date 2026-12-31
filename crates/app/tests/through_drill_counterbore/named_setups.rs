//! A program gouge names only the operations that reach the cell in their setup frame.
//! Provenance: our own quarter-turned plate and drill fixture.

use std::process::Command;

use super::{add, drill_op, plate, world_with, World};
use camcraft_app::commands::{
    AlignPartToSetup, CreateSetup, GenerateOperation, History, SetSetupStockSource, SetSetupWorkOffset,
    SetStock,
};
use camcraft_app::geometry::Point3;
use camcraft_app::mcp::Server;
use camcraft_app::posting::{post_setup_unwritten, sim_clause, verification_report};
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::setup_align::AlignPreset;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;
use camcraft_app::stock_sim::simulate_document;
use serde_json::{json, Value};

const HOLE: (f64, f64) = (0.0, 0.0);
const GOUGE_IN_FIRST: (f64, f64) = (10.0, -6.0);
const GOUGE_IN_SECOND: (f64, f64) = (6.0, 10.0);
const MAIN_GOUGE: &str = concat!(
    "gouge: program cuts below the model in 202 cell(s), worst 15.78 mm into the part ",
    "at (6.11, 7.30, z -1.03) in setup Setup2 (a column cut 17.58 mm below the model top)"
);

fn program(first_gouges: bool, second_gouges: bool) -> World {
    let (world, mut h) = world_with(plate(false));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let first = if first_gouges { GOUGE_IN_FIRST } else { HOLE };
    add(&world, &mut h, "DrillFront", drill_op(first, true, None));

    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::TurnZ90).expect("turn the part"));
    h.execute(&world, SetSetupWorkOffset::new(&world, "Setup2", Some(1)).expect("G55"));
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    let second = if second_gouges { GOUGE_IN_SECOND } else { HOLE };
    add(&world, &mut h, "DrillTurned", drill_op(second, true, None));
    world
}

fn refusal(first_gouges: bool, second_gouges: bool, expected_names: &str) {
    let world = program(first_gouges, second_gouges);
    let dev = simulate_document(&world).expect("program verdict").dev;
    let problem = sim_clause(&world).problem.expect("the drill removes material in the solid web");
    let post = post_setup_unwritten(&world).expect_err("the program refuses to post");
    println!("{post}");
    println!("verdict: {} gouge cells, worst column {:.3} mm, tolerance {:.3} mm", dev.gouge_cells, dev.max_gouge, dev.tol);
    assert_eq!(dev.gouge_cells, 202);
    assert!((dev.max_gouge - 17.581).abs() < 0.0005, "{}", dev.max_gouge);
    assert!((dev.tol - 0.010).abs() < 1e-9, "{}", dev.tol);
    assert!(verification_report(&world).problems.contains(&problem));
    assert_eq!(post, format!("post blocked - {problem}"));
    assert_eq!(problem, format!("{MAIN_GOUGE}{expected_names}"));
}

#[test]
fn a_gouge_from_the_first_setup_names_the_earlier_operation() {
    refusal(true, false, " - reached by DrillFront (setup Setup1)");
}

#[test]
fn a_gouge_from_the_turned_setup_names_its_operation() {
    refusal(false, true, " - reached by DrillTurned (setup Setup2)");
}

#[test]
fn a_cell_reached_in_both_setup_frames_names_both_operations() {
    refusal(true, true, " - reached by DrillFront (setup Setup1), DrillTurned (setup Setup2)");
}

#[test]
fn matching_moves_on_another_stock_block_are_not_named() {
    let world = program(true, true);
    let mut h = History::default();
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::Own).expect("use another block"));
    let loc = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 22.0 }, loc).expect("own stock"));
    h.execute(&world, GenerateOperation::new(&world, "DrillTurned").expect("generate on the new block"));
    let problem = sim_clause(&world).problem.expect("the second block gouges");
    assert!(problem.ends_with(" - reached by DrillTurned (setup Setup2)"), "{problem}");
}

#[test]
fn a_flip_names_the_gouge_on_the_carried_underside() {
    let (world, mut h) = world_with(plate(false));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    // At this off-hole location the solid part begins at Z 15. The
    // Z 12 plunge cuts into that part; after the flip it is on the underside.
    add(&world, &mut h, "DrillFront", drill_op(GOUGE_IN_FIRST, false, Some(12.0)));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip the part"));
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::FromPrevious));
    add(&world, &mut h, "DrillTurned", drill_op(HOLE, true, None));
    let dev = simulate_document(&world).expect("program verdict").dev;
    let actual = dev.max_gouge_at.expect("located underside gouge");
    assert!((actual.z - 3.0).abs() < 0.3, "{actual:?}");
    let problem = sim_clause(&world).problem.expect("the first drill gouges the underside");
    println!("{problem}");
    assert!(problem.ends_with(" - reached by DrillFront (setup Setup1)"), "{problem}");
}

#[test]
fn cli_and_mcp_keep_the_named_refusal_when_the_gouging_program_is_opened() {
    let world = program(true, false);
    let problem = sim_clause(&world).problem.expect("the first setup gouges");
    let dir = tempfile::tempdir().expect("scratch folder");
    let input = dir.path().join("two-setups.camproj");
    let output = dir.path().join("refused.nc");
    project::save(&world, &input).expect("save fixture");

    let exe = env!("CARGO_BIN_EXE_camcraft-cli");
    let verify = Command::new(exe).arg("process").arg(&input).output().expect("run CLI verify");
    let stdout = String::from_utf8_lossy(&verify.stdout);
    let stderr = String::from_utf8_lossy(&verify.stderr);
    assert_eq!(verify.status.code(), Some(1), "{stdout}\n{stderr}");
    let report: Value = serde_json::from_str(stdout.lines().last().expect("CLI verification report")).expect("verification JSON");
    assert_eq!(report["gate"]["ok"], json!(false), "{report}");
    assert!(report["gate"]["problems"].as_array().expect("gate problems").contains(&json!(problem)), "{report}");
    let post = Command::new(exe).arg("process").arg(&input).arg("-o").arg(&output).output().expect("run CLI post");
    let stderr = String::from_utf8_lossy(&post.stderr);
    assert_eq!(post.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains(&format!("post blocked - {problem}")), "{stderr}");
    assert!(!output.exists());

    let mut server = Server::new();
    server.handle(&json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}))
        .expect("initialize");
    let mut call = |id, name, arguments| {
        let reply = server.handle(&json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {
            "name": name, "arguments": arguments,
        }})).expect("tool reply");
        reply["result"].clone()
    };
    let opened = call(1, "open_project", json!({"path": input.display().to_string()}));
    assert_ne!(opened["isError"], json!(true), "{opened}");
    let verify = call(2, "verify", json!({}));
    let report = &verify["structuredContent"];
    assert_eq!(report["gate"]["ok"], json!(false), "{verify}");
    assert!(report["gate"]["problems"].as_array().expect("gate problems").contains(&json!(problem)), "{verify}");
    assert!(report["findings"].as_array().expect("findings").iter().any(|f| {
        f["kind"] == "post_gate" && f["message"].as_str() == Some(problem.as_str()) && f["blocks_post"] == true
    }), "{verify}");
    let post = call(3, "post", json!({"output": output.display().to_string()}));
    assert_eq!(post["isError"], json!(true), "{post}");
    let why = post["content"][0]["text"].as_str().expect("MCP refusal");
    assert!(why.contains(&format!("post blocked - {problem}")), "{why}");
    assert!(!output.exists());
    assert_eq!(problem, format!("{MAIN_GOUGE} - reached by DrillFront (setup Setup1)"));
}

#[test]
fn two_setups_drilling_the_modelled_hole_post_cleanly() {
    let world = program(false, false);
    let dev = simulate_document(&world).expect("program verdict").dev;
    let clause = sim_clause(&world);
    let report = verification_report(&world);
    let post = post_setup_unwritten(&world);
    println!("clean fixture: {} gouge cells; sim {clause:?}; gate {report:?}; post {:?}", dev.gouge_cells, post.as_ref().err());
    assert_eq!(dev.gouge_cells, 0);
    assert_eq!(clause.problem, None);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert!(post.is_ok(), "{:?}", post.err());
}

#[test]
fn an_undersize_stock_clip_names_no_operation_at_the_cell_it_convicts() {
    let (world, mut h) = world_with(plate(false));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    add(&world, &mut h, "DrillFront", drill_op(HOLE, true, None));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    assert_eq!(setup_stock::effective(&world, "Setup2"), Some(StockSource::Own));
    let loc = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 16.0 }, loc).expect("undersize stock"));
    add(&world, &mut h, "DrillTurned", drill_op(HOLE, true, None));
    let problem = sim_clause(&world).problem.expect("the clip leaves stock below the model");
    println!("{problem}");
    assert!(problem.starts_with("gouge: program cuts below the model in "), "{problem}");
    assert!(!problem.contains("reached by"), "{problem}");
    assert!(problem.ends_with(" - no operation could be identified at this cell"), "{problem}");
}
