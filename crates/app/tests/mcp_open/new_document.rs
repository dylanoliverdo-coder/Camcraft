//! The blank document (#6880): one app function, `world::blank_document`,
//! that the window's File > New and MCP's `new_document` both call.
//! Gate map (#4691): covers app::world, app::mcp (document_tools, live,
//! background) and app::project.
//! Pinned: after an inch document with a machine, a post, post options,
//! program info, a component table, a work offset, a material and an
//! active setup, the blank saves byte-for-byte as a fresh session's
//! document - so a document singleton that the project file saves and the
//! blank keeps fails here, whether or not this list names it; the user's
//! theme and colour vision carry over; a live session refuses the tool.
//! Provenance: our own tests over our own tools.

use super::{Client, tmp_dir, write_box_stl};
use camcraft_app::commands::{History, color_vision_of, color_vision_set, theme_of, theme_set};
use camcraft_app::schema::{ColorVision, ThemeRef};
use camcraft_app::units::{self, Unit};
use camcraft_app::{posting, project, ribbon, setup, world};
use serde_json::{Value, json};
use std::path::Path;

fn saved(c: &mut Client, path: &Path) -> Value {
    c.ok("save_project", json!({ "path": path }));
    let text = std::fs::read_to_string(path).expect("read the saved project");
    serde_json::from_str(&text).expect("a project file is JSON")
}

/// An inch document that sets each document singleton the MCP door can
/// reach, with a model, a setup, a tool and an operation.
fn furnished(dir: &Path) -> Client {
    let mut c = Client::new();
    let stl = dir.join("part.stl");
    write_box_stl(&stl);
    c.ok("import_model", json!({ "path": stl }));
    c.ok("set_units", json!({ "unit": "inch" }));
    c.ok("load_machine", json!({ "builtin": "VMC 3-axis" }));
    c.ok("select_post", json!({ "post": "Fanuc" }));
    c.ok("set_post_options", json!({ "skip_stops": true }));
    c.ok(
        "set_program",
        json!({ "number": 1234, "comment": "LAST DOC" }),
    );
    c.ok("set_work_offset", json!({ "word": "G55" }));
    c.ok("set_work_material", json!({ "material": "mild_steel" }));
    c.ok(
        "set_stock",
        json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }),
    );
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok(
        "add_operation",
        json!({ "kind": "Face", "tool": "EM-0400-2FL" }),
    );
    let listed = c.ok("list_tool_components", json!({}));
    let row = &listed["components"][0];
    let component = if row["component"].is_object() {
        row["component"].clone()
    } else {
        row.clone()
    };
    assert!(
        component.is_object(),
        "the component library lists a component: {listed}"
    );
    c.ok("upsert_tool_component", json!({ "component": component }));
    c
}

#[test]
fn new_document_saves_exactly_as_a_fresh_session() {
    let dir = tmp_dir("new-document-blank");
    let fresh = saved(&mut Client::new(), &dir.join("fresh.camproj"));
    let mut c = furnished(&dir);
    let before = saved(&mut c, &dir.join("before.camproj"));
    assert_ne!(
        before, fresh,
        "the furnished document must differ from a blank one"
    );

    let answer = c.ok("new_document", json!({}));
    assert_eq!(answer["new_document"], json!(true), "{answer}");
    // The job reads as a fresh session's, the file name included (none).
    assert_eq!(
        c.ok("get_job", json!({})),
        Client::new().ok("get_job", json!({}))
    );
    let blank = saved(&mut c, &dir.join("blank.camproj"));
    // Every document singleton the project file saves is at its default:
    // one left over from the inch document shows as a difference here.
    assert_eq!(
        blank, fresh,
        "a new document holds a singleton of the last document"
    );
    // Undo history is gone, as after open_project.
    c.refused("undo", json!({}));
    c.refused("redo", json!({}));
}

#[test]
fn new_document_has_no_file_to_save_over() {
    let dir = tmp_dir("new-document-path");
    let mut c = furnished(&dir);
    c.ok("save_project", json!({ "path": dir.join("doc.camproj") }));
    c.ok("new_document", json!({}));
    let why = c.refused("save_project", json!({}));
    assert!(why.contains("pass a path"), "{why}");
}

#[test]
fn blank_document_resets_each_singleton_and_keeps_the_preferences() {
    let prev = world::new_world();
    units::set(&prev, Unit::Inches);
    posting::post_set(
        &prev,
        &camcraft_app::post_source::PostRef::Named("Fanuc".into()),
    );
    setup::set_active(&prev, Some("Setup9".into()));
    setup::set_document_work_offset(&prev, Some(3));
    ribbon::pinned_set(&prev, &[2, 5]);
    theme_set(&prev, &ThemeRef::Named("Light".into()));
    color_vision_set(&prev, ColorVision::Deutan);

    let blank = world::blank_document(&prev);
    assert_eq!(units::of(&blank), Unit::default());
    assert_eq!(
        posting::post_of(&blank),
        camcraft_app::post_source::PostRef::default()
    );
    assert_eq!(setup::stored_active(&blank), None);
    assert_eq!(setup::document_work_offset(&blank), None);
    assert!(ribbon::pinned_of(&blank).is_empty());
    // The preferences are the user's, not the document's (#877).
    assert_eq!(theme_of(&blank), ThemeRef::Named("Light".into()));
    assert_eq!(color_vision_of(&blank), ColorVision::Deutan);

    // The generic net: the blank saves as a fresh world does.
    let dir = tmp_dir("blank-document-world");
    let (a, b) = (dir.join("blank.camproj"), dir.join("fresh.camproj"));
    project::save(&blank, &a).expect("save the blank");
    project::save(&world::new_world(), &b).expect("save a fresh world");
    let read = |p: &Path| std::fs::read_to_string(p).expect("read back");
    assert_eq!(
        read(&a),
        read(&b),
        "the blank saves differently from a fresh world"
    );
}

#[test]
fn a_live_session_refuses_new_document() {
    let w = world::new_world();
    units::set(&w, Unit::Inches);
    let mut history = History::default();
    let line = json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call",
        "params": { "name": "new_document", "arguments": {} } })
    .to_string();
    let ans = camcraft_app::mcp::answer_live(&w, &mut history, None, &line);
    let reply: Value =
        serde_json::from_str(&ans.reply.expect("a call gets a reply")).expect("JSON");
    assert_eq!(reply["result"]["isError"], json!(true), "{reply}");
    let why = reply["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(why.contains("File > New"), "{why}");
    assert_eq!(
        units::of(&w),
        Unit::Inches,
        "the refused call changed the document"
    );
}
