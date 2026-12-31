//! #9696: who gives the feeds of a new operation. Each kind, each door that makes one, and the edges of
//! the rule: a mark put in a file by hand.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::open_feeds, app::hole_pattern_op, app::project (the version of the open feeds),
//! app::cut_recipe.

use camcraft_app::commands::History;
use camcraft_app::cut_recipe::{self, CutRecipe};
use camcraft_app::open_feeds::{self, pair};
use camcraft_app::operation::{KindInfo, seed_params};
use camcraft_app::project;
use camcraft_app::world::new_world;
use serde_json::{Value, json};

use super::CUTTER;
use super::chain::in_mild_steel;
use super::new_operations::{Doc, index, tool};

/// The kinds with a cutting and a plunge feed that take no mark, each with its reason: a new kind
/// goes red here until somebody decides.
#[test]
fn each_kind_with_the_two_feeds_takes_the_marks_or_is_named_here() {
    const RATED: [&str; 2] = ["Drill", "Thread"]; // the post refuses more than their tool states (#2598)
    let mut without = Vec::new();
    for (i, info) in KindInfo::ALL.iter().enumerate() {
        let p = seed_params(i);
        let fields = project::params_to_json(&p);
        let has = |key: &str| fields.as_object().and_then(|o| o.values().next()).is_some_and(|f| f[key].is_number());
        let lathe = info.admits(camcraft_app::machine::Kind::Lathe) && !info.admits(camcraft_app::machine::Kind::Mill);
        if has("feed") && has("plunge_feed") && !open_feeds::takes(&p) && !lathe && !RATED.contains(&info.label) {
            without.push(info.label);
        }
    }
    assert!(without.is_empty(), "{without:?}");
}

/// Each place of the program that makes an operation, and does it say that nobody gave the feeds? A new
/// place goes red here until somebody decides.
#[test]
fn each_door_that_makes_an_operation_is_known() {
    const MARKS: [&str; 5] = ["app/src/mcp/edit.rs", "app/src/mcp/pockets.rs", "app/src/commands/sketch_recipe.rs", "app/src/hole_pattern_op.rs", "ui/src/state.rs"];
    const OTHERS: [(&str, &str); 8] = [
        ("app/src/commands/face_to_size.rs", "marks what its request does not name (#9636)"),
        ("app/src/commands/operation/recipe.rs", "the marks of the recipe"),
        ("app/src/commands/operation/params_patch/ctor.rs", "the patch door of add_operation"),
        ("app/src/commands/operation/create.rs", "the command"),
        ("app/src/commands/setup_probe.rs", "a probe"),
        ("app/src/mcp/agie_inspection.rs", "a reference that cuts nothing"),
        ("ui/src/state_per_op.rs", "a reference that cuts nothing"),
        ("app/src/operation/hole_groups.rs", "a Drill for each group of holes"),
    ];
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates");
    let mut stack = vec![root.join("app/src"), root.join("ui/src")];
    let mut found = Vec::new();
    while let Some(dir) = stack.pop() {
        for path in std::fs::read_dir(dir).expect("folder").flatten().map(|e| e.path()) {
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let name = path.strip_prefix(root).expect("inside").to_string_lossy().replace('\\', "/");
            if !name.ends_with(".rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("source");
            // The tests of a file stand at its end.
            let program = text.split("#[cfg(test)]\nmod ").next().unwrap_or_default();
            let makes = program.lines().filter(|l| !l.trim_start().starts_with("//")).any(|l| ["CreateOperation::new", "CreateOperation::with_", "CreateOperation::for_setup", "CreateOperation::agie"].iter().any(|c| l.contains(c)));
            if makes {
                found.push((name, program.contains("WithOpenFeeds::new")));
            }
        }
    }
    // A file that is a test as a whole.
    found.retain(|(name, _)| !["test", "regression", "stamp_", "fixture", "op_draft_"].iter().any(|t| name.contains(t)));
    for (name, marks) in &found {
        assert!(*marks || OTHERS.iter().any(|(n, _)| n == name), "{name} makes an operation: who gave its feeds?");
    }
    for name in MARKS {
        assert!(found.contains(&(name.to_owned(), true)), "{name}: {found:?}");
    }
}

/// A Bore of a hole pattern, and one whose request names a feed.
#[test]
fn a_bore_of_a_hole_pattern_has_the_marks() {
    let mut c = in_mild_steel();
    for (name, params, want) in [("OPEN", json!({}), (150.0, 37.0)), ("GIVEN", json!({ "feed": 333.0 }), (333.0, 37.0))] {
        c.ok("add_hole_pattern", json!({ "kind": "Bore", "tool": CUTTER, "name": name, "pattern": { "points": [[0.0, 0.0]] }, "diameter": 16.0, "depth": 2.0, "params": params }));
        let op = c.ops().into_iter().find(|o| o["name"] == name).expect(name)["params"]["bore"].clone();
        assert_eq!((op["feed"].as_f64(), op["plunge_feed"].as_f64()), (Some(want.0), Some(want.1)), "{name}");
    }
}

/// The mark on a pocket in a file of an older version, put there by hand: the stored numbers run, and
/// the open says it. A Face keeps its mark.
#[test]
fn a_mark_that_the_version_of_the_file_does_not_know_is_not_taken() {
    for (kind, taken) in [("2D Pocket", false), ("Face", true)] {
        let mut d = Doc::new(tool(4000.0, 400.0, &[]), None);
        d.add(index(kind)).expect(kind);
        let mut doc: Value = serde_json::from_str(&project::save_text(&d.w).expect("save")).expect("json");
        doc["version"] = json!(88);
        let w = new_world();
        let notes = project::open_noted(&w, &doc.to_string()).expect("open");
        let again = Doc { w, h: History::default() };
        assert_eq!(pair(&again.op().1.params), Some(if taken { (400.0, 100.0) } else { (1200.0, 300.0) }), "{kind}");
        assert_eq!(format!("{notes:?}").contains("nobody gave its feeds"), !taken, "{kind}: {notes:?}");
        let row = CutRecipe::capture(&d.w, "Op", "R").expect("recipe");
        let mut lib: Value = serde_json::from_str(&cut_recipe::to_text(&[row]).expect("library")).expect("json");
        lib["version"] = json!(1);
        assert_eq!(cut_recipe::parse(&lib.to_string()).expect("read")[0].open_feeds.any(), taken, "{kind}: a recipe");
    }
}
