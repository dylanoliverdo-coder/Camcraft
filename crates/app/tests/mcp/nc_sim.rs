//! Provenance: synthetic milling programs over the MCP server's own document.

use super::Client;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const TOOL: &str = "simulate_gcode";
const NC: &str = "G21 G90 G54\nT7 M6\nG0 X1 Y0 Z9\nG0 Z2\nG1 X2 F100\nG0 Z9\nM30\n";

fn args(path: &Path) -> Value {
    json!({ "path": path, "initial_position_mm": [0, 0, 10] })
}

#[test]
fn reports_stock_sections_and_a_rapid_on_its_nc_line_without_editing_the_job() {
    let dir = tempfile::tempdir_in(".").expect("temporary directory in server scope");
    let path = dir.path().join("program.nc");
    fs::write(&path, NC).expect("NC fixture");

    let mut client = Client::new();
    client.ok("add_setup", json!({}));
    client.ok(
        "set_stock",
        json!({ "box": { "dx": 12, "dy": 12, "dz": 5 } }),
    );
    client.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    client.ok(
        "add_operation",
        json!({ "kind": "Face", "tool": "EM-0400-2FL" }),
    );
    let before = client.ok("get_job", json!({}));

    let mut input = args(&path);
    input["setup"] = json!("Setup1");
    input["dialect"] = json!("fanuc");
    input["tool_map"] = json!({ "7": "EM-0400-2FL" });
    let report = client.ok(TOOL, input.clone());
    assert_eq!(report["section_count"], json!(1), "{report}");
    assert_eq!(report["move_count"], json!(4), "{report}");
    let section = &report["sections"][0];
    assert_eq!(section["tool_number"], json!(7), "{section}");
    assert_eq!(section["tool"], json!("EM-0400-2FL"), "{section}");
    assert_eq!(section["first_line"], json!(3), "{section}");
    for axis in ["cells_x", "cells_y"] {
        assert!(
            report["stock"][axis].as_u64().is_some_and(|n| n > 0),
            "{report}"
        );
    }
    assert!(
        report["stock"]["cell_mm"].as_f64().is_some_and(|n| n > 0.0),
        "{report}"
    );
    assert_eq!(report["stock"]["max_top_z_mm"], json!(5.0), "{report}");
    assert!(report["deviation"].is_null(), "{report}");
    let rapid_at = |report: &Value, line: u64| {
        report["findings"].as_array().is_some_and(|findings| {
            findings
                .iter()
                .any(|f| f["kind"] == "rapid_in_stock" && f["line"] == line)
        })
    };
    assert!(rapid_at(&report, 4) && !rapid_at(&report, 3), "{report}");

    input["initial_position_mm"] = json!([0, 0, 2]);
    let starts_in_stock = client.ok(TOOL, input);
    assert!(rapid_at(&starts_in_stock, 3), "{starts_in_stock}");

    assert_eq!(client.ok("get_job", json!({})), before);
    client.ok("undo", json!({}));
    assert_eq!(client.ok("get_job", json!({}))["operations"], json!([]));
}

#[test]
fn refuses_missing_stock_unmapped_tools_and_malformed_nc_by_name() {
    let dir = tempfile::tempdir_in(".").expect("temporary directory in server scope");
    let path = dir.path().join("program.nc");
    fs::write(&path, NC).expect("NC fixture");
    let mut client = Client::new();
    client.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    let mut input = args(&path);
    let why = client.refused(TOOL, input.clone());
    assert!(why.contains("line 3: unmapped tools T7"), "{why}");

    input["tool_map"] = json!({ "7": "no such cutter" });
    let why = client.refused(TOOL, input.clone());
    assert!(
        why.contains("line 3: unmapped tools T7") && why.contains("no such cutter"),
        "{why}"
    );

    input["tool_map"] = json!({ "7": "EM-0400-2FL" });
    let why = client.refused(TOOL, input.clone());
    assert!(why.contains("no stock") && !why.contains("line "), "{why}");

    fs::write(&path, "G21 G90\nT7 M6\nG0 X?\n").expect("malformed fixture");
    let why = client.refused(TOOL, input);
    assert!(
        why.contains("does not parse") && why.contains("line 3"),
        "{why}"
    );
}

#[test]
fn refuses_cumulative_cycle_work_before_expanding_the_offending_line() {
    let dir = tempfile::tempdir_in(".").expect("temporary directory in server scope");
    let path = dir.path().join("cycles.nc");
    // Both blocks fit the parser's per-block cap. The second block would
    // exceed the coordinate range during expansion if it were executed.
    fs::write(
        &path,
        "G21 G90 G54\nT7 M6\nG91 G99 G81 X1 Z-1 R0 L10000 F100\nX10000 L10000\n",
    )
    .expect("NC fixture");
    let why = Client::new().refused(TOOL, args(&path));
    assert!(
        why.contains("line 4: value out of range: program exceeds the 100000-move budget"),
        "{why}"
    );
}

#[test]
fn refuses_an_unknown_start_unsupported_dialect_and_invalid_setup_or_map() {
    let mut client = Client::new();
    let why = client.refused(TOOL, json!({ "path": "program.nc" }));
    assert!(why.contains("initial_position_mm"), "{why}");

    let mut input = args(Path::new("program.nc"));
    input["dialect"] = json!("picomax_klartext");
    let why = client.refused(TOOL, input.clone());
    assert!(
        why.contains("unsupported dialect 'picomax_klartext'"),
        "{why}"
    );
    input["dialect"] = Value::Null;
    input["setup"] = json!("OtherSetup");
    let why = client.refused(TOOL, input.clone());
    assert!(why.contains("no setup named 'OtherSetup'"), "{why}");
    input["setup"] = Value::Null;
    input["tool_map"] = json!({ "invalid": "Cutter" });
    let why = client.refused(TOOL, input);
    assert!(why.contains("tool_map key 'invalid'"), "{why}");
}

#[test]
fn refuses_out_of_scope_non_regular_oversized_and_non_utf8_paths() {
    let outside = tempfile::NamedTempFile::new().expect("file outside server cwd");
    let dir = tempfile::tempdir_in(".").expect("temporary directory in server scope");
    let mut client = Client::new();
    let why = client.refused(TOOL, args(outside.path()));
    assert!(
        why.contains("inside the headless server's working directory"),
        "{why}"
    );
    #[cfg(unix)]
    {
        let link = dir.path().join("escape.nc");
        std::os::unix::fs::symlink(outside.path(), &link).expect("link out of scope");
        let why = client.refused(TOOL, args(&link));
        assert!(
            why.contains("inside the headless server's working directory"),
            "{why}"
        );
    }

    let why = client.refused(TOOL, args(dir.path()));
    assert!(why.contains("regular file"), "{why}");
    let path = dir.path().join("large.nc");
    let file = fs::File::create(&path).expect("NC fixture");
    file.set_len(16 * 1024 * 1024 + 1).expect("oversized file");
    drop(file);
    let why = client.refused(TOOL, args(&path));
    assert!(why.contains("16 MiB limit"), "{why}");

    fs::write(&path, [0xff]).expect("invalid UTF-8 fixture");
    let why = client.refused(TOOL, args(&path));
    assert!(why.contains("valid UTF-8"), "{why}");
}

/// #7190: the built-in Tormach PathPilot post retracts with `G53 G0 Z0` and
/// parks with `G30` around each tool change. The simulator reads that program
/// unmodified once the caller states the machine positions, and refuses it by
/// parameter name while they are unknown: it never places a machine move at a
/// guessed spot.
#[test]
fn simulates_an_unmodified_tormach_pathpilot_program_given_its_machine_positions() {
    let dir = tempfile::tempdir_in(".").expect("temporary directory in server scope");
    let block = dir.path().join("block.stl");
    super::write_box_stl(&block);
    let mut client = Client::new();
    client.ok("import_model", json!({ "path": block }));
    client.ok("set_stock", json!({ "box": { "dx": 50, "dy": 50, "dz": 20 } }));
    client.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    client.ok("edit_tool", json!({ "name": "EM-0400-2FL", "patch": { "rpm": 6000.0 } }));
    client.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL" }));
    let generated = client.ok("generate", json!({}));
    assert_eq!(generated["generated"][0]["status"], json!("ok"), "{generated}");
    client.ok("load_machine", json!({ "builtin": "Tormach 770MX" }));
    client.ok("select_post", json!({ "post": "Tormach PathPilot" }));
    let path = dir.path().join("tormach.nc");
    client.ok("post", json!({ "output": path }));
    let posted = fs::read_to_string(&path).expect("posted program");
    assert!(posted.contains("G53 G0 Z0") && posted.contains("G30"), "{posted}");

    let mut input = args(&path);
    input["dialect"] = json!("tormach");
    let why = client.refused(TOOL, input.clone());
    assert!(
        why.contains("G53") && why.contains("work_origin_machine_mm"),
        "a G53 move without a known work origin is refused by parameter name: {why}"
    );
    input["work_origin_machine_mm"] = json!([-100, -50, -250]);
    let why = client.refused(TOOL, input.clone());
    assert!(
        why.contains("G30") && why.contains("g30_machine_mm"),
        "a G30 without a known G30 position is refused by parameter name: {why}"
    );
    input["g30_machine_mm"] = json!([0, 0, 0]);
    let report = client.ok(TOOL, input.clone());
    assert!(
        report["move_count"].as_u64().is_some_and(|n| n > 0),
        "{report}"
    );
    let gouges = report["findings"]
        .as_array()
        .map_or(0, |f| f.iter().filter(|f| f["kind"] == "gouge").count());
    assert_eq!(gouges, 0, "{report}");
    let retract = posted
        .lines()
        .position(|l| l.contains("G53 G0 Z0"))
        .map(|i| i + 1)
        .expect("retract line");
    assert!(
        report["findings"].as_array().is_some_and(|f| f
            .iter()
            .any(|f| f["kind"] == "rapid_not_judged" && f["line"] == retract)),
        "the toolless retract on line {retract} is reported, not hidden: {report}"
    );
    // The stroke does not depend on the tool: a toolless rapid out of the
    // 770MX's X travel is a machine finding on its own line.
    let call = posted
        .lines()
        .find(|l| l.contains("M6"))
        .expect("tool call line");
    let stroke = dir.path().join("stroke.nc");
    fs::write(
        &stroke,
        format!("G21 G90 G54\nG0 X5000 Y0 Z9\nG0 X0 Y0 Z9\n{call}\nG0 X0 Y0 Z8\nM30\n"),
    )
    .expect("toolless stroke fixture");
    let mut out_of_stroke = input.clone();
    out_of_stroke["path"] = json!(stroke);
    let report = client.ok(TOOL, out_of_stroke);
    assert!(
        report["findings"]
            .as_array()
            .is_some_and(|f| f.iter().any(|f| f["kind"] == "machine" && f["line"] == 2)),
        "the toolless rapid out of the X stroke on line 2 is a machine finding: {report}"
    );

    let mut far = input.clone();
    far["g30_machine_mm"] = json!([0, 0, 1.0e9]);
    let why = client.refused(TOOL, far);
    assert!(why.contains("g30_machine_mm must be within"), "{why}");
    let home = dir.path().join("home.nc");
    fs::write(&home, "G21 G90 G54\nT7 M6\nG28\nM30\n").expect("G28 fixture");
    input["path"] = json!(home);
    let why = client.refused(TOOL, input.clone());
    assert!(
        why.contains("line 3: G28") && why.contains("g28_machine_mm"),
        "{why}"
    );
    // Only rapids may come before the first tool call: a feed there still refuses.
    fs::write(&home, "G21 G90 G54\nG53 G0 Z0\nG1 X5 F100\nT7 M6\nG0 Z9\nM30\n")
        .expect("toolless feed fixture");
    let why = client.refused(TOOL, input);
    assert!(why.contains("line 2: the program moves before any tool call"), "{why}");
}

/// Review 6370189315 of #7190: `work_origin_machine_mm` is the zero of the
/// setup's work offset (G54) only. A program that rapids in G55 before its
/// tool call and then changes to G54 must not move by zero, as if both
/// offsets shared that zero: with no machine mounted it is refused by name
/// (the zero of G55 is unknown), never a clean report on line 4. With both
/// zeros stated by `G10 L2`, the same moves give a finding on that rapid.
#[test]
fn refuses_an_offset_change_whose_other_zero_is_unknown_without_a_machine() {
    let dir = tempfile::tempdir_in(".").expect("temporary directory in server scope");
    let block = dir.path().join("block.stl");
    super::write_box_stl(&block);
    let mut client = Client::new();
    client.ok("import_model", json!({ "path": block }));
    client.ok("set_stock", json!({ "box": { "dx": 50, "dy": 50, "dz": 20 } }));
    client.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    let path = dir.path().join("offsets.nc");
    fs::write(
        &path,
        "G21 G90 G55\nG0 X0 Y0 Z40\nG54 T1 M6\nG0 X10 Y10\nG0 Z45\nM30\n",
    )
    .expect("offset change fixture");
    let mut input = args(&path);
    input["work_origin_machine_mm"] = json!([-100, -50, -250]);
    let why = client.refused(TOOL, input.clone());
    assert!(
        why.contains("line 3") && why.contains("zero of G55 is unknown"),
        "the change from G55 is refused by the unknown offset's name: {why}"
    );
    assert!(
        !why.contains("give work_origin_machine_mm"),
        "the refusal does not ask for a parameter that does not cover G55: {why}"
    );

    // Control: both zeros stated, the G55 rapid lands 35 mm under the G54
    // Z40, and the next rapid is judged on its own line.
    fs::write(
        &path,
        "G21 G90 G10 L2 P1 X-100 Y-50 Z-250\nG10 L2 P2 X-100 Y-50 Z-285\nG55\nG0 X0 Y0 Z40\nG54 T1 M6\nG0 X10 Y10\nG0 Z45\nM30\n",
    )
    .expect("stated offsets fixture");
    let report = client.ok(TOOL, input);
    assert!(
        report["findings"].as_array().is_some_and(|f| f.iter().any(|f| f["line"] == 6
            && (f["kind"] == "rapid_in_part" || f["kind"] == "rapid_in_stock"))),
        "with both zeros known the rapid on line 6 is a finding: {report}"
    );
}

#[test]
fn discovers_the_tool_only_in_headless_mcp() {
    use camcraft_app::commands::History;
    use camcraft_app::mcp::{answer_live, provider};

    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    let has_tool = |rows: &Value| {
        rows.as_array()
            .expect("tool list")
            .iter()
            .any(|row| row["name"] == TOOL)
    };
    let listed = Client::new().request("tools/list", json!({}));
    assert!(has_tool(&listed["result"]["tools"]));

    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let answer = answer_live(&world, &mut history, None, &request.to_string());
    let listed: Value =
        serde_json::from_str(&answer.reply.expect("live reply")).expect("JSON reply");
    assert!(!has_tool(&listed["result"]["tools"]));
    assert!(!has_tool(&json!(provider::tools(
        provider::Provider::Anthropic
    ))));
    assert!(!has_tool(&provider::prompt_context(&json!({}))["tools"]));
    assert!(
        provider::parse_prompt(
            &json!({ "tool": TOOL, "arguments": args(Path::new("program.nc")) }).to_string()
        )
        .is_err()
    );
}

#[test]
fn script_calls_are_refused_before_dispatch() {
    let result = camcraft_app::script::run("cam.call('simulate_gcode', {})");
    assert!(!result.ok, "{:?}", result.errors);
    assert!(
        result
            .errors
            .iter()
            .any(|e| e.contains("only in headless MCP")),
        "{:?}",
        result.errors
    );
}

#[test]
fn even_an_approved_live_call_is_refused_before_dispatch() {
    use camcraft_app::commands::History;
    use camcraft_app::mcp::{LiveGate, LiveOptions, answer_live_with};

    let world = camcraft_app::world::new_world();
    let mut history = History::default();
    let input = args(Path::new("program.nc"));
    let options = LiveOptions {
        gate: LiveGate::allow_once(TOOL, input.clone()),
        ..Default::default()
    };
    let request = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": TOOL, "arguments": input }
    });
    let answer = answer_live_with(&world, &mut history, None, &request.to_string(), &options);
    assert!(answer.tool.is_none());
    let reply: Value =
        serde_json::from_str(&answer.reply.expect("live reply")).expect("JSON reply");
    assert_eq!(reply["result"]["isError"], json!(true), "{reply}");
    assert!(
        reply["result"]["content"][0]["text"]
            .as_str()
            .is_some_and(|s| s.contains("only in headless MCP")),
        "{reply}"
    );
}

#[test]
fn leaked_temp_dirs_in_the_server_cwd_are_git_ignored() {
    // A killed run leaves `.tmpXXXX` here; it must not void the gate's tree check (#7327).
    let git = std::process::Command::new("git")
        .args(["check-ignore", "-q", "--no-index", ".tmpAbC123/program.nc"])
        .status();
    if let Ok(status) = git {
        assert!(status.success(), "a leaked .tmp* directory is not ignored");
    }
}
