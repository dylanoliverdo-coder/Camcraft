//! #9636: a face to size without given feeds runs the feed of its tool after each door that
//! changes the numbers of the tool, the tool, the material or the setup; a given feed stays;
//! and a command that does not concern the operation changes nothing. Posted with Fanuc.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::open_feeds, app::commands (ImportTools, SetOperationSetup, EditOperationParams),
//! app::project (the key `open_feeds`).

use serde_json::{json, Value};

use super::chain::{face, in_mild_steel, mill, posted, rows, to};
use super::{tmp_dir, Client, CUTTER};

/// The file of the document of `c`, without the path of its last save.
pub(super) fn file(c: &mut Client, tag: &str) -> String {
    let dir = tmp_dir(tag);
    let at = dir.join("job.camproj").display().to_string();
    c.ok("save_project", json!({ "path": at }));
    let text = std::fs::read_to_string(&at).expect("the file");
    let _ = std::fs::remove_dir_all(&dir);
    text
}

/// Import the tools of a document with these rows, in `mode`.
pub(super) fn import(c: &mut Client, tag: &str, patch: Value, mode: &str) {
    let dir = tmp_dir(tag);
    let at = dir.join("lib.camtools").display().to_string();
    let mut other = Client::new();
    mill(&mut other, CUTTER, 150.0);
    other.ok("edit_tool", patch);
    other.ok("export_tool_library", json!({ "path": at }));
    c.ok("import_tool_library", json!({ "path": at, "mode": mode }));
    let _ = std::fs::remove_dir_all(&dir);
}

fn feeds(c: &mut Client) -> Vec<(f64, f64)> {
    let ops = c.ops();
    let of = |op: &Value, key: &str| op["params"]["face"][key].as_f64().expect("a feed");
    ops.iter().map(|op| (of(op, "feed"), of(op, "plunge_feed"))).collect()
}

pub(super) fn stainless(feed: f64) -> Value {
    json!({ "name": CUTTER, "patch": { "rpm": 4000.0, "feed": 400.0, "cutting_data": [
        { "material": "unknown", "rpm": 4000.0, "feed": 400.0 },
        { "material": "mild_steel", "rpm": 2000.0, "feed": 300.0 },
        { "material": "stainless_304", "rpm": 1500.0, "feed": feed },
    ] } })
}

#[test]
fn an_import_that_updates_or_replaces_the_tool_takes_the_feeds_along() {
    for mode in ["update", "replace"] {
        let mut c = in_mild_steel();
        face(&mut c, json!({}));
        let was = file(&mut c, "import-was");
        import(&mut c, "import", rows(CUTTER, 170.0), mode);
        let now = file(&mut c, "import-now");
        assert_eq!(posted(&mut c, "import-mild"), ["S2000", "F42.", "F170."], "{mode}");
        c.ok("undo", json!({})); // the paths
        c.ok("undo", json!({}));
        assert_eq!(file(&mut c, "import-undone"), was, "{mode}: undo gives the same file");
        c.ok("redo", json!({}));
        assert_eq!(file(&mut c, "import-redone"), now, "{mode}: redo too");
        to(&mut c, "stainless_304");
        assert_eq!(posted(&mut c, "import-chain"), ["S1500", "F20.", "F80."], "{mode}");
    }
    // The import states another feed for the material in force.
    let mut c = in_mild_steel();
    face(&mut c, json!({}));
    import(&mut c, "import-lower", rows(CUTTER, 60.0), "update");
    assert_eq!(posted(&mut c, "import-60"), ["S2000", "F15.", "F60."]);
}

#[test]
fn a_row_that_comes_later_another_setup_and_a_shipped_mill_give_the_feed_too() {
    let mut c = in_mild_steel();
    face(&mut c, json!({}));
    to(&mut c, "brass");
    let mut patch = rows(CUTTER, 150.0);
    patch["patch"]["cutting_data"].as_array_mut().expect("rows").push(json!({ "material": "brass", "rpm": 1000.0, "feed": 60.0 }));
    c.ok("edit_tool", patch);
    assert_eq!(posted(&mut c, "later-row"), ["S1000", "F15.", "F60."]);

    let mut c = Client::new();
    mill(&mut c, CUTTER, 150.0);
    for (setup, material) in [("SECOND", "stainless_304"), ("ONE", "mild_steel")] {
        c.ok("add_setup", json!({ "name": setup })); // it is the active one then
        c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
        to(&mut c, material);
    }
    face(&mut c, json!({ "name": "F" }));
    assert_eq!(feeds(&mut c), [(150.0, 37.0)], "the other setup only");
    c.ok("set_operation_setup", json!({ "operation": "F", "setup": "SECOND" }));
    assert_eq!(feeds(&mut c), [(80.0, 20.0)]);
    c.ok("undo", json!({}));
    assert_eq!(feeds(&mut c), [(150.0, 37.0)]);

    // A mill of the catalog states F3000; then its feed is F400.
    let mut c = Client::new();
    c.ok("add_tool", json!({ "catalog": CUTTER }));
    c.ok("set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    face(&mut c, json!({}));
    assert_eq!(feeds(&mut c), [(1200.0, 300.0)]);
    c.ok("edit_tool", json!({ "name": CUTTER, "patch": { "rpm": 4000.0, "feed": 400.0 } }));
    assert_eq!(posted(&mut c, "catalog"), ["S4000", "F100.", "F400."]);
}

/// An agent that names a feed gives it, also with the number that runs. So does a suggestion that
/// the user takes.
#[test]
fn a_feed_that_is_named_or_taken_is_given() {
    let mut c = in_mild_steel();
    face(&mut c, json!({ "name": "F" }));
    c.ok("edit_operation", json!({ "name": "F", "params": { "feed": 150.0 } }));
    c.ok("edit_tool", rows(CUTTER, 90.0));
    assert_eq!(feeds(&mut c), [(150.0, 22.0)], "the feed is given, the plunge feed is not");
    c.ok("undo", json!({}));
    c.ok("undo", json!({}));
    c.ok("edit_tool", rows(CUTTER, 90.0));
    assert_eq!(feeds(&mut c), [(90.0, 22.0)], "the undo of the edit makes it a feed that nobody gave");

    c.ok("edit_operation", json!({ "name": "F", "params": { "feed": 70.0 } }));
    c.ok("edit_tool", rows(CUTTER, 60.0));
    assert_eq!(feeds(&mut c)[0].0, 70.0);
    let asked = c.ok("suggest_cutting_data", json!({ "operation": "F" }))["feed"].as_f64().expect("a feed");
    c.ok("apply_cutting_data", json!({ "operation": "F" }));
    c.ok("edit_tool", rows(CUTTER, 50.0));
    let now = feeds(&mut c)[0];
    assert!((now.0 - asked).abs() < 1e-6 && now.1 == 12.0, "{now:?}, {asked}");
}

/// What does not concern the operation keeps its path, its feeds and its marks.
#[test]
fn a_command_beside_the_operation_changes_nothing_of_it() {
    let mut c = in_mild_steel();
    mill(&mut c, "OTHER", 90.0);
    face(&mut c, json!({ "name": "F" }));
    c.ok("generate", json!({}));
    let of = |c: &mut Client, tag: &str| -> Value {
        let doc: Value = serde_json::from_str(&file(c, tag)).expect("json");
        let ops: Vec<Value> = doc["entities"].as_array().expect("entities").iter().filter(|e| e["name"] == json!("F")).map(|e| e["operation"].clone()).collect();
        assert_eq!(ops.len(), 1);
        assert!(ops[0]["stamp"].is_u64() && ops[0]["open_feeds"] == json!({ "feed": true, "plunge_feed": true }), "{}", ops[0]["open_feeds"]);
        assert_eq!(ops[0]["params"]["face"]["feed"], json!(1200.0), "the stored number");
        ops[0].clone()
    };
    let was = of(&mut c, "beside");
    for (what, args) in [
        ("rename_tool", json!({ "name": "OTHER", "new_name": "THIRD" })),
        ("edit_tool", rows("THIRD", 55.0)),
        ("add_operation", json!({ "kind": "Face", "tool": "THIRD", "source": "stock", "name": "G" })),
        ("edit_operation", json!({ "name": "G", "params": { "feed": 33.0 } })),
        ("rename_operation", json!({ "name": "F", "new_name": "Top" })),
        ("delete_operation", json!({ "name": "G" })),
        ("undo", json!({})),
        ("add_setup", json!({ "name": "SECOND" })),
    ] {
        c.ok(what, args);
        let (mut now, mut was) = (of(&mut c, "beside"), was.clone());
        for op in [&mut now, &mut was] {
            // The label is the edit; a second operation and a setup give this one its place.
            ["label", "order", "setup"].iter().for_each(|key| drop(op.as_object_mut().expect("op").remove(*key)));
        }
        let keys = now.as_object().into_iter().flatten().filter(|(k, v)| was.get(k.as_str()) != Some(*v)).map(|(k, _)| k).collect::<Vec<_>>();
        assert!(now == was, "{what}: {keys:?}");
    }
    c.ok("delete_operation", json!({ "name": "F" }));
    c.ok("undo", json!({}));
    assert_eq!(of(&mut c, "beside")["open_feeds"], was["open_feeds"], "it comes back with its marks");
    // The tool of the operation gets a new name: its numbers are the same.
    c.ok("rename_tool", json!({ "name": CUTTER, "new_name": "MILL" }));
    assert_eq!(of(&mut c, "beside")["open_feeds"], was["open_feeds"]);
    assert_eq!(feeds(&mut c)[0], (150.0, 37.0));
}

/// A file of an older build has no mark, and an older build ignores the key: there the numbers of
/// before run. The file of now keeps the marks.
#[test]
fn a_file_keeps_the_marks_and_without_them_it_has_the_numbers_of_before() {
    let mut c = in_mild_steel();
    face(&mut c, json!({}));
    let text = file(&mut c, "marks");
    let dir = tmp_dir("marks-open");
    let at = dir.join("job.camproj");
    let path = json!({ "path": at.display().to_string() });
    std::fs::write(&at, &text).expect("write");
    let mut again = Client::new();
    again.ok("open_project", path.clone());
    assert_eq!((feeds(&mut again), file(&mut again, "marks-again")), (vec![(150.0, 37.0)], text.clone()));
    let mut doc: Value = serde_json::from_str(&text).expect("json");
    for op in doc["entities"].as_array_mut().expect("entities").iter_mut().filter_map(|e| e["operation"].as_object_mut()) {
        assert!(op.remove("open_feeds").is_some());
    }
    std::fs::write(&at, doc.to_string()).expect("write");
    let mut old = Client::new();
    old.ok("open_project", path);
    assert_eq!(feeds(&mut old), [(1200.0, 300.0)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The F words of the program are the feeds that MCP shows, with a cap in force and without one.
#[test]
fn the_posted_feeds_are_those_that_are_shown() {
    for (given, tool, want) in [
        (json!({}), 150.0, (150.0, 37.0)),
        (json!({}), 1400.0, (1200.0, 300.0)),
        (json!({ "feed": 210.0, "plunge_feed": 55.0 }), 150.0, (210.0, 55.0)),
        (json!({ "plunge_feed": 60.0 }), 150.0, (150.0, 60.0)),
        // A tool of less than F1: a post can write that as F0.
        (json!({}), 0.4, (1.0, 1.0)),
    ] {
        let mut c = in_mild_steel();
        c.ok("edit_tool", rows(CUTTER, tool));
        face(&mut c, given);
        assert_eq!(feeds(&mut c), [want]);
        let words = posted(&mut c, "shown");
        let f = |v: f64| format!("F{v}.");
        let mut feeds: Vec<&String> = words.iter().filter(|w| w.starts_with('F')).collect();
        feeds.dedup();
        assert!(feeds.iter().all(|w| **w == f(want.0) || **w == f(want.1)) && words.contains(&f(want.0)) && words.contains(&f(want.1)), "{words:?} and {want:?}");
    }
}
