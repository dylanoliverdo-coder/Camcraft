//! #7127: a tool loaded by hand (a wired touch probe) takes no changer
//! pocket, posts no `Tn M6` on the Tormach PathPilot post, and its mark
//! is set by the undoable tool command and the MCP `edit_tool` and kept
//! by the project file (the v102 step).
//! Provenance: issue #7127; our own fixtures over our own commands.

use camcraft_app::commands::{AddTool, ChangeTool, CreateOperation, GenerateOperation};
use camcraft_app::machine::check_document;
use camcraft_app::model;
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::probing::{ProbeDir, ProbeMode};
use camcraft_app::project;
use camcraft_app::schema::PostRef;
use camcraft_post::post::options::OptionValue;
use serde_json::json;

use super::{catalog_tool, faced_doc, reference};

const PROBE: &str = "PRB-0400";

fn probe_op() -> OpParams {
    OpParams::Probe {
        clearance_z: Height::of(HeightReference::TopOfModel, 25.0),
        mode: ProbeMode::Face,
        dir: ProbeDir::ZNeg,
        dir_y: ProbeDir::YPos,
        target: [0.0, 0.0, 18.0],
        radius: 10.0,
        size: [0.0, 0.0],
        approach: 5.0,
        overtravel: 1.0,
        backoff: 1.0,
        fast_feed: 300.0,
        slow_feed: 30.0,
        depth: 3.0,
        inset: 5.0,
        set_wcs: None,
        tolerance: 0.5,
    }
}

/// The faced document plus one measure-only probe op; the probe marked
/// manual load through `ChangeTool` when `manual`.
fn doc(manual: bool) -> (flecs_ecs::prelude::World, camcraft_app::commands::History) {
    let (world, mut h) = faced_doc();
    h.execute(&world, AddTool::new(&world, PROBE, catalog_tool(PROBE)).expect("probe tool"));
    if manual {
        let marked = camcraft_app::tools::Tool { manual_load: true, ..catalog_tool(PROBE) };
        h.execute(&world, ChangeTool::new(&world, PROBE, marked).expect("mark the probe"));
    }
    let src = SrcRef::Entity("part".into());
    h.execute(&world, CreateOperation::new(&world, "Probe1", PROBE, src, probe_op()).expect("probe op"));
    h.execute(&world, GenerateOperation::new(&world, "Probe1").expect("generate"));
    (world, h)
}

#[test]
fn a_manual_load_tool_takes_no_changer_pocket() {
    let mut one = reference();
    one.tool_count = Some(1);
    let (world, _h) = doc(false);
    let c = check_document(&world, &one).expect("checks");
    assert!(c.problems.iter().any(|p| p.contains("2 tools, the changer holds 1")), "{:?}", c.problems);
    let (world, _h) = doc(true);
    let c = check_document(&world, &one).expect("checks");
    assert!(!c.problems.iter().any(|p| p.contains("changer")), "the hand-loaded probe needs no pocket: {:?}", c.problems);
}

#[test]
fn the_tormach_post_writes_stops_and_no_tool_change_for_a_manual_probe() {
    let cps = posting::builtin_post_text("Tormach PathPilot").expect("built-in post");
    let dir = std::env::temp_dir().join(format!("camcraft-7127-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let (world, _h) = doc(true);
    let number = camcraft_app::tool_numbers::number_of(&world, PROBE).expect("probe number");
    let program = posting::post_script(&world, &dir.join("prog.nc"), cps).expect("posts").program;
    let change = format!("T{number} M6");
    assert!(!program.lines().any(|l| l == change), "no changer call for the hand-loaded probe:\n{program}");
    let load = format!("(MSG, LOAD T{number} {PROBE} BY HAND - NO TOOL CHANGE)");
    let unload = format!("(MSG, REMOVE T{number} {PROBE} BY HAND)");
    assert_eq!(program.lines().filter(|l| *l == load).count(), 1, "{program}");
    assert_eq!(program.lines().filter(|l| *l == unload).count(), 1, "{program}");
    assert!(program.lines().any(|l| l == format!("G43 H{number}")), "{program}");
    // The same document without the mark: the changer call is there.
    let (world, _h) = doc(false);
    let program = posting::post_script(&world, &dir.join("prog.nc"), cps).expect("posts").program;
    assert!(program.lines().any(|l| l == change), "{program}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// #9867: LinuxCNC with Retract None states no height for the two stops of a
/// hand-loaded tool: no program is written, and the refusal names the tool.
#[test]
fn linuxcnc_with_retract_none_refuses_a_hand_loaded_tool_by_name() {
    let post = PostRef::Named("LinuxCNC".into());
    let cps = posting::builtin_post_text("LinuxCNC").expect("built-in post");
    let dir = std::env::temp_dir().join(format!("camcraft-9867-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("prog.nc");
    let try_post = |manual: bool, mode: &str| {
        let (world, _h) = doc(manual);
        let options = [("retractMode".to_owned(), OptionValue::Str(mode.to_owned()))].into();
        let out = posting::post_script_for_post_with_options(&world, &file, &post, cps, Some(&options));
        assert_eq!(out.is_ok(), file.exists(), "a refused program is not written");
        let _ = std::fs::remove_file(&file);
        (camcraft_app::tool_numbers::number_of(&world, PROBE).expect("probe number"), out.map(|p| p.program))
    };
    let (number, out) = try_post(true, "none");
    let why = out.expect_err("no lift is written");
    assert!(why.contains(&format!("T{number} {PROBE}")) && why.contains("Retract option None"), "{why}");
    let program = try_post(true, "g28").1.expect("G28 lifts Z");
    let stop = format!("G91 G28 Z0\nG90\nM5\n(MSG, LOAD T{number} {PROBE} BY HAND - NO TOOL CHANGE)\nM0");
    assert!(program.contains(&stop), "{program}");
    // Without the mark the changer moves Z at its M6: None posts.
    let program = try_post(false, "none").1.expect("no hand-loaded tool");
    assert!(program.contains(&format!("T{number} M6")) && !program.contains("BY HAND"), "{program}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn mcp(server: &mut camcraft_app::mcp::Server, name: &str, args: serde_json::Value) -> (bool, serde_json::Value) {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = server.handle(&msg).expect("a request gets a response");
    let result = &reply["result"];
    let refused = result["isError"] == json!(true);
    (refused, if refused { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() })
}

#[test]
fn mcp_marks_a_tool_manual_load_and_the_project_file_keeps_it() {
    let mut server = camcraft_app::mcp::Server::new();
    let init = json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } });
    server.handle(&init).expect("the server answers");
    let (refused, body) = mcp(&mut server, "add_tool", json!({ "catalog": PROBE }));
    assert!(!refused, "{body}");
    let (refused, body) = mcp(&mut server, "edit_tool", json!({ "name": PROBE, "patch": { "manual_load": true } }));
    assert!(!refused, "{body}");
    assert_eq!(body["definition"]["manual_load"], json!(true), "{body}");
    let dir = std::env::temp_dir().join(format!("camcraft-7127-mcp-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("job.camproj");
    let (refused, body) = mcp(&mut server, "save_project", json!({ "path": file.to_string_lossy() }));
    assert!(!refused, "{body}");
    let text = std::fs::read_to_string(&file).expect("saved");
    let saved: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(saved["version"], json!(project::MANUAL_LOAD_PROJECT_VERSION), "a manual-load tool steps the file");
    let world = camcraft_app::world::new_world();
    project::load(&world, &file).expect("loads");
    let e = model::find_by_name(&world, PROBE).expect("probe");
    assert!(model::tool_of(&world, &e).expect("tool").manual_load, "the mark survives the round trip");
    // Clearing it writes nothing and keeps the version of the other records.
    let (refused, body) = mcp(&mut server, "edit_tool", json!({ "name": PROBE, "patch": { "manual_load": false } }));
    assert!(!refused, "{body}");
    assert_eq!(body["definition"].get("manual_load"), None, "{body}");
    let _ = std::fs::remove_dir_all(&dir);
}
