//! #9636: each command that writes an operation back keeps its stored feeds. A command that reads
//! the feeds that run and writes them back would put 150 in the place of 1200. The document has a
//! face to size and a new pocket without feeds; the twin has the same two with the stored numbers
//! given, which are the operations of before.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::open_feeds and each command of app::commands that MCP has for an operation.

use serde_json::{json, Value};

use super::chain::{face, mill, rows, to};
use super::feed_doors::file;
use super::sequences::stored;
use super::{tmp_dir, Client, CUTTER};

/// A part under a face to size `F` in setup ONE, a Face `G` beside it, and setup SECOND.
fn job(given: bool) -> Client {
    let mut c = Client::new();
    mill(&mut c, CUTTER, 150.0);
    mill(&mut c, "OTHER", 90.0);
    for (setup, material) in [("SECOND", "stainless_304"), ("ONE", "mild_steel")] {
        c.ok("add_setup", json!({ "name": setup }));
        c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
        to(&mut c, material);
    }
    let dir = tmp_dir("each-part");
    let stl = dir.join("part.stl");
    std::fs::write(&stl, cube()).expect("write");
    c.ok("import_model", json!({ "path": stl.display().to_string(), "name": "part" }));
    let _ = std::fs::remove_dir_all(&dir);
    let feeds = if given { json!({ "name": "F", "feed": 1200.0, "plunge_feed": 300.0 }) } else { json!({ "name": "F" }) };
    face(&mut c, feeds);
    // The numbers that a new pocket stores there are 150 and 300; the twin has them given.
    let feeds = if given { json!({ "feed": 150.0, "plunge_feed": 300.0 }) } else { json!({}) };
    c.ok("add_operation", json!({ "kind": "2D Pocket", "tool": CUTTER, "source": "stock", "name": "G", "params": feeds }));
    c
}

/// A cube of 10 mm, as ASCII STL.
fn cube() -> String {
    let v = |i: usize| [if i & 1 > 0 { 10.0 } else { 0.0 }, if i & 2 > 0 { 10.0 } else { 0.0 }, if i & 4 > 0 { 10.0 } else { 0.0 }];
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut out = String::from("solid part\n");
    for [a, b, c, d] in faces {
        for t in [[a, b, c], [a, c, d]] {
            out += "facet normal 0 0 0\nouter loop\n";
            for i in t {
                let [x, y, z] = v(i);
                out += &format!("vertex {x} {y} {z}\n");
            }
            out += "endloop\nendfacet\n";
        }
    }
    out + "endsolid part\n"
}

/// The commands that write an operation, or what it stands on, each one on a new document.
fn commands(lib: &str) -> Vec<(&'static str, Vec<(&'static str, Value)>)> {
    let one = |name: &'static str, args: Value| (name, vec![(name, args)]);
    vec![
        one("edit_operation", json!({ "name": "F", "params": { "stepover": 5.0 } })),
        ("edit_operation: spindle", vec![("edit_operation", json!({ "name": "F", "params": { "spindle_rpm": 1800.0 } }))]),
        ("edit_operation: after", vec![("edit_operation", json!({ "name": "F", "after": "optional-stop" }))]),
        one("set_operation_coolant", json!({ "name": "F", "coolant": "off" })),
        one("set_operation_suppressed", json!({ "name": "F", "suppressed": true })),
        one("rename_operation", json!({ "name": "F", "new_name": "Top" })),
        one("reorder_operation", json!({ "name": "G", "target": "F" })),
        one("set_tool", json!({ "operation": "F", "tool": "OTHER" })),
        one("set_operation_setup", json!({ "operation": "F", "setup": "SECOND" })),
        one("set_operation_area", json!({ "operation": "F", "area": { "offset": 1.0 } })),
        one("set_operation_geometry", json!({ "operation": "F", "picks": [{ "model": "part", "id": "TOP" }] })),
        one("set_operation_do_not_touch", json!({ "operation": "F", "clearance": 1.0, "picks": [{ "model": "part", "id": "TOP" }] })),
        one("set_tool_holder", json!({ "tool": CUTTER, "library": "BT30 ER20" })),
        one("generate", json!({})),
        one("rename_tool", json!({ "name": CUTTER, "new_name": "MILL" })),
        ("rename_tool: with a path", vec![("generate", json!({})), ("rename_tool", json!({ "name": CUTTER, "new_name": "MILL" }))]),
        one("edit_tool", rows(CUTTER, 170.0)),
        one("set_tool_number", json!({ "tool": CUTTER, "number": 17 })),
        one("duplicate_tool", json!({ "name": CUTTER })),
        one("set_stock_material", json!({ "material": "stainless_304" })),
        one("set_work_material", json!({ "material": "brass" })),
        one("set_stock", json!({ "box": { "dx": 90.0, "dy": 60.0, "dz": 20.0 } })),
        one("set_setup_stock_source", json!({ "setup": "ONE", "source": "from_previous" })),
        one("reorder_setup", json!({ "name": "ONE", "position": 1 })),
        one("activate_setup", json!({ "name": "SECOND" })),
        one("turn_part", json!({ "deg": [0.0, 0.0, 90.0] })),
        (
            "a tilted plane on a part that moves",
            vec![
                ("set_operation_geometry", json!({ "operation": "F", "picks": [{ "model": "part", "id": "TOP" }] })),
                ("set_tilt_from_face", json!({ "name": "F", "face": { "model": "part", "id": "TOP" } })),
                ("move_model", json!({ "name": "part", "position": [3.0, 2.0, 0.0] })),
            ],
        ),
        one("move_model", json!({ "name": "part", "position": [3.0, 0.0, 0.0] })),
        one("set_wcs", json!({ "stock_point": { "x": "min", "y": "min", "z": "max" } })),
        one("set_units", json!({ "unit": "inch" })),
        one("load_machine", json!({ "builtin": "VMC 3-axis" })),
        one("create_pattern_folder", json!({ "pattern": { "type": "linear", "dir": [1, 0], "count": 2, "spacing": 5 }, "members": ["F"] })),
        ("delete_operation and undo", vec![("delete_operation", json!({ "name": "F" })), ("undo", json!({}))]),
        ("edit, undo and redo", vec![("edit_operation", json!({ "name": "F", "params": { "stepover": 5.0 } })), ("undo", json!({})), ("redo", json!({}))]),
        ("apply_cut_recipe", vec![("save_cut_recipe", json!({ "operation": "F", "name": "R", "library": lib })), ("apply_cut_recipe", json!({ "recipe": "R", "name": "H", "library": lib }))]),
        one("apply_cutting_data", json!({ "operation": "G" })),
        ("a given feed", vec![("edit_operation", json!({ "name": "F", "params": { "feed": 77.0 } }))]),
        ("a taken suggestion", vec![("apply_cutting_data", json!({ "operation": "F" }))]),
    ]
}

#[test]
fn each_command_that_writes_an_operation_keeps_its_stored_feeds() {
    let dir = tmp_dir("each-lib");
    let mut wrong = Vec::new();
    // Each command on the face to size, and then on the new pocket (#9696).
    let both_ways = |calls: Vec<(&'static str, Value)>| calls.into_iter().map(|(n, a)| (n, a.to_string().replace("\"F\"", "\"#\"").replace("\"G\"", "\"F\"").replace("\"#\"", "\"G\"").parse().expect("json"))).collect::<Vec<(_, Value)>>();
    // It is the last one already, so nothing puts it there.
    let on_the_pocket = commands("LIB").into_iter().filter(|(what, _)| *what != "reorder_operation").map(|(what, calls)| (what, both_ways(calls)));
    for (at, (what, calls)) in commands("LIB").into_iter().chain(on_the_pocket).enumerate() {
        let mut both = [job(false), job(true)];
        for (i, c) in both.iter_mut().enumerate() {
            assert_eq!(stored(c).iter().find(|o| o.0 == "F").map(|o| (o.1, o.2)), Some((1200.0, 300.0)), "the job");
            for (name, args) in &calls {
                let lib = dir.join(format!("{at}-{i}.json")).display().to_string();
                let top = c.ok("list_features", json!({ "model": "part" }))["faces"][0]["id"].clone();
                let args = args.to_string().replace("\"LIB\"", &json!(lib).to_string()).replace("\"TOP\"", &top.to_string());
                let (refused, said) = c.call(name, serde_json::from_str(&args).expect("json"));
                if refused {
                    wrong.push(format!("{what}: {name} is refused: {said}"));
                }
            }
        }
        let [ours, before] = &mut both;
        let (a, b) = (stored(ours), stored(before));
        let marks = file(ours, "each-marks").matches("\"open_feeds\"").count();
        let want = match what {
            "a given feed" => 2, // the plunge feed keeps its mark
            "apply_cut_recipe" => 3,
            _ => 2,
        };
        if a != b || marks != want {
            wrong.push(format!("{what}: {a:?}, before {b:?}, {marks} operations with a mark"));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A door that hands over a feed gives it, whatever the number is: the one that runs, the stored
/// one, or another one. After it the feed is the one of the twin, also when the tool changes.
#[test]
fn a_door_that_hands_over_a_feed_gives_it_whatever_the_number_is() {
    type Door = fn(&mut Client, f64, f64);
    let patch: Door = |c, feed, plunge| {
        c.ok("edit_operation", json!({ "name": "F", "params": { "feed": feed, "plunge_feed": plunge } }));
    };
    let feed_alone: Door = |c, feed, _| {
        c.ok("edit_operation", json!({ "name": "F", "params": { "feed": feed } }));
    };
    let plunge_alone: Door = |c, _, plunge| {
        c.ok("edit_operation", json!({ "name": "F", "params": { "plunge_feed": plunge } }));
    };
    for (what, door, given) in [("both", patch, (true, true)), ("the feed", feed_alone, (true, false)), ("the plunge feed", plunge_alone, (false, true))] {
        for (feed, plunge) in [(150.0, 37.0), (1200.0, 300.0), (77.0, 11.0)] {
            let mut both = [job(false), job(true)];
            for c in &mut both {
                door(c, feed, plunge);
            }
            for row in [170.0, 60.0, 1500.0] {
                for c in &mut both {
                    c.ok("edit_tool", rows(CUTTER, row));
                }
                let [ours, before] = &mut both;
                assert_eq!(stored(ours), stored(before), "{what} {feed} {plunge}: the stored numbers");
                let runs = shown(ours);
                assert!(!given.0 || runs.0 == feed, "{what} {feed} at F{row}: {runs:?}");
                assert!(!given.1 || runs.1 == plunge, "{what} {plunge} at F{row}: {runs:?}");
            }
        }
    }
}

/// The feeds of `F` that MCP shows.
fn shown(c: &mut Client) -> (f64, f64) {
    let ops = c.ops();
    let f = ops.iter().find(|op| op["operation"] == json!("F") || op["name"] == json!("F")).expect("F")["params"]["face"].clone();
    (f["feed"].as_f64().expect("a feed"), f["plunge_feed"].as_f64().expect("a feed"))
}

/// A suggestion that is the feed that runs, and one that is the stored feed: the user took it, so it
/// is given. The answer has the feed that runs after it.
#[test]
fn a_suggestion_with_the_number_that_stands_there_is_given() {
    for (what, diameter, speed) in [("the feed that runs", 10.0, json!(null)), ("the stored feed", 11.778, json!(4000.0))] {
        let mut both = [job(false), job(true)];
        for c in &mut both {
            c.ok("edit_tool", json!({ "name": CUTTER, "patch": { "diameter": diameter } }));
            let asked = c.ok("suggest_cutting_data", json!({ "operation": "F" }))["feed"].as_f64().expect("a feed");
            if speed.is_null() {
                // The tool states the suggested feed already, at another speed.
                c.ok("edit_tool", rows(CUTTER, asked));
            } else {
                assert_eq!(asked, 1200.0, "{what}");
                c.ok("edit_operation", json!({ "name": "F", "params": { "spindle_rpm": speed } }));
            }
            let said = c.ok("apply_cutting_data", json!({ "operation": "F" }))["feed"].as_f64().expect("a feed");
            assert_eq!((said, shown(c).0), (asked, asked), "{what}: the answer and the operation");
        }
        for row in [900.0, 60.0] {
            for c in &mut both {
                c.ok("edit_tool", rows(CUTTER, row));
            }
            let [ours, before] = &mut both;
            assert_eq!(stored(ours), stored(before), "{what}");
            assert_eq!(shown(ours).0, shown(before).0, "{what} at F{row}");
        }
    }
}

/// Each MCP command is in the table above, or it is one of these: it writes no operation that
/// exists, or it writes through the door of one that is in the table.
#[test]
fn each_mcp_command_is_judged() {
    let mut c = Client::new();
    let list = c.request("tools/list", json!({}));
    let all: Vec<String> = list["result"]["tools"].as_array().expect("tools").iter().filter_map(|t| t["name"].as_str().map(str::to_owned)).collect();
    assert!(all.len() > 150, "{}", all.len());
    let table: Vec<&str> = commands("LIB").iter().flat_map(|(_, calls)| calls.iter().map(|(name, _)| *name)).collect();
    let missing: Vec<&String> = all.iter().filter(|name| !table.contains(&name.as_str()) && !BESIDE.contains(&name.as_str())).collect();
    assert!(missing.is_empty(), "does it write an operation? In the table with it, else beside: {missing:?}");
}

/// Views, files, and what makes or moves another thing. An operation that goes along with a part, a
/// fixture or a setup is written by `turn_places` (`turn_part`, `move_model`) or by
/// `SetOperationSetup`; a tool by the import is in `feed_doors.rs`.
const BESIDE: &[&str] = &[
    "import_model", "add_operation", "list_features", "add_setup", "set_planner",
    "activate_document", "add_accessory", "add_builtin_vise", "add_fixture", "add_fixture_plate", "add_hole_pattern",
    "add_mod_vise_pair", "add_picked_hole", "add_program_entry", "add_quick_op", "add_sketch_recipe", "add_tool",
    "align_model_to_z_plane", "align_part_cylinder", "attach_tool_body_piece", "clear_tool_body", "close_document",
    "confirm_fixture_gap", "convert_tool_step_to_profile", "convert_tools_to_components", "create_agie_inspection",
    "create_indexable_mill", "create_model_group", "create_shared_geometry", "delete_cut_recipe",
    "delete_library_component", "delete_model", "delete_model_group", "delete_pattern_folder", "delete_profile",
    "delete_setup", "delete_shared_geometry", "delete_tool", "delete_tool_component", "derive_fixture_profile",
    "detect_holes", "detect_plate_grid", "detect_pockets", "detect_threads", "duplicate_model", "edit_machine",
    "edit_pattern_folder", "edit_program_entry", "edit_sketch_recipe", "edit_user_holder", "electrode_from_faces",
    "export_agie_inspection", "export_fixture_dxf", "export_holders", "export_setup_sheet_pdf", "export_sim_job",
    "export_tool_holder_dxf", "export_tool_library", "face_to_size", "finish_setup_guide", "fit_stock",
    "get_fixture_clearance", "get_fixture_findings", "get_fixture_profile", "get_job", "get_operation_do_not_touch",
    "get_operation_geometry", "get_plate_grid", "get_post_options", "get_readback", "get_rotary_stack",
    "get_selection", "get_setup_incoming_stock", "get_setup_trunnion", "get_sheet_report", "get_thread_infeed",
    "get_tool_assembly", "get_tool_body", "get_tool_cutter_profile", "import_dxf", "import_dxf_fixture",
    "import_holders", "import_probe_results", "import_svg", "import_tool_holder_dxf", "import_tool_library",
    "insert_outline_text", "insert_text", "lay_part_on_face", "lay_part_on_points", "list_cut_recipes",
    "list_documents", "list_holder_library", "list_operation_types", "list_posts", "list_shared_geometries",
    "list_sheet_tabs", "list_threads", "list_tips", "list_tool_catalog", "list_tool_components", "locate_part",
    "mark_operation_reviewed", "measure", "model_brep", "move_dxf_profile", "move_fixture", "move_model_group",
    "move_model_to_group", "move_profile_chains", "nest_sheet", "new_document", "open_project", "pick_in_box",
    "pick_sheet_tab", "place_on_plate", "place_setup_origin", "post", "preview_post", "refit_mod_vise",
    "remove_fixture", "remove_model_from_group", "remove_picked_hole", "remove_tool_body_piece", "rename_cut_recipe",
    "rename_model_group", "rename_shared_geometry", "render_stock", "repair_model", "replace_threads",
    "restore_threads", "rotate_model_group", "save_library_component", "save_post_script", "save_project",
    "seat_fixture", "select_post", "set_accessory", "set_fixture_clearance_threshold", "set_fixture_fixed",
    "set_fixture_plate", "set_fixture_profile", "set_lathe_insert_zone", "set_lathe_tool_body", "set_mod_jaw",
    "set_model_group_members", "set_model_link", "set_part_axes", "set_part_in_spindle",
    "set_pattern_instance_enabled", "set_pattern_members", "set_post_options", "set_program", "set_raw_stock_only",
    "set_setup_nose_to_axis", "set_setup_post", "set_setup_probe_work_offset", "set_setup_trunnion",
    "set_setup_wcs_from_pivot", "set_sheet_job", "set_table_station", "set_thread_infeed",
    "set_tool_assembly", "set_tool_body", "set_tool_component_mesh", "set_tool_cutter_params",
    "set_tool_cutter_profile", "set_vise", "set_wcs_circle_centre", "set_wcs_flip", "set_wcs_from_features",
    "set_work_offset", "set_workholding_max_rpm", "simulate_gcode", "split_profile", "suggest_cutting_data",
    "sync_tool_component", "turn_fixture", "upsert_tool_component", "verify", "vouch_model_fidelity",
];
