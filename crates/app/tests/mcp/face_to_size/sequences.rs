//! #9636: the sequences in which a remembered feed went wrong in an earlier form of the rule. Each
//! one runs on a face to size without feeds and on a twin whose feeds are given, 1200 and 300. The
//! twin is the operation of before. The stored numbers stay the same, and what is posted is never
//! faster; where the twin has too much feed for a tooth, it posts nothing.
//!
//! Provenance: our own fixture; no vendor material consulted.
//!
//! Gate map: in the `mcp` suite, under face_to_size (crates/app/tests/mcp.rs);
//! covers app::open_feeds, app::commands (ApplyCutRecipe, SetOperationSetup).

use serde_json::{json, Value};

use super::chain::posted;
use super::feed_doors::file;
use super::{tmp_dir, Client, CUTTER};

fn tool(name: &str, rows: &[(&str, f64, f64)]) -> Value {
    let table: Vec<Value> = rows.iter().map(|(m, rpm, feed)| json!({ "material": m, "rpm": rpm, "feed": feed })).collect();
    let mut patch = json!({ "rpm": rows[0].1, "feed": rows[0].2 });
    // The general row alone is no table: the numbers of the tool say the same.
    if rows.len() > 1 {
        patch["cutting_data"] = json!(table);
    }
    json!({ "name": name, "patch": patch })
}

/// The stored feeds of each operation, by its name.
pub(super) fn stored(c: &mut Client) -> Vec<(String, f64, f64)> {
    let doc: Value = serde_json::from_str(&file(c, "stored")).expect("json");
    let ops = doc["entities"].as_array().expect("entities").iter().filter(|e| e["operation"].is_object());
    ops.filter_map(|e| {
        let kind = e["operation"]["params"].as_object()?.values().next()?.clone();
        Some((e["name"].as_str()?.to_owned(), kind["feed"].as_f64()?, kind["plunge_feed"].as_f64()?))
    })
    .collect()
}

/// The feeds that MCP shows.
fn runs(c: &mut Client) -> Vec<(f64, f64)> {
    let of = |op: &Value, key: &str| op["params"].as_object().and_then(|p| p.values().next()).and_then(|k| k[key].as_f64()).expect("a feed");
    c.ops().iter().map(|op| (of(op, "feed"), of(op, "plunge_feed"))).collect()
}

/// Run `steps` on the two documents and post both; the feeds that the first one runs.
fn against_the_twin(what: &str, steps: &[(&str, Value)]) -> Vec<(f64, f64)> {
    let mut both = [Client::new(), Client::new()];
    for (at, (name, args)) in steps.iter().enumerate() {
        for (i, c) in both.iter_mut().enumerate() {
            let mut args = args.clone();
            if i == 1 && *name == "face_to_size" {
                for (key, feed) in [("feed", 1200.0), ("plunge_feed", 300.0)] {
                    if args[key].is_null() {
                        args[key] = json!(feed);
                    }
                }
            }
            if args["library"].is_string() {
                args["library"] = json!(format!("{}{i}.json", args["library"].as_str().unwrap_or_default()));
            }
            c.ok(name, args);
        }
        let [ours, twin] = &mut both;
        assert_eq!(stored(ours), stored(twin), "{what}, step {at}: the stored numbers");
        let now = runs(ours);
        assert!(now.iter().zip(runs(twin)).all(|(o, t)| o.0 <= t.0 && o.1 <= t.1), "{what}, step {at}: {now:?}");
    }
    let [ours, twin] = &mut both;
    let now = runs(ours);
    let words = |c: &mut Client| -> Vec<f64> { posted(c, "twin").iter().filter_map(|w| w.strip_prefix('F')?.trim_end_matches('.').parse().ok()).collect() };
    let a = words(ours);
    assert!(!a.is_empty(), "{what}");
    // A move or a new row leaves F1200 on the twin: it can be too much for a tooth, and then the
    // twin has no program.
    let dir = tmp_dir("twin-post");
    twin.ok("generate", json!({}));
    let (refused, why) = twin.call("post", json!({ "output": dir.join("twin.nc").display().to_string(), "post": "Fanuc" }));
    let _ = std::fs::remove_dir_all(&dir);
    if refused {
        assert!(why.to_string().contains("feed 1200 at") && why.to_string().contains("lower the feed"), "{what}: {why}");
        return now;
    }
    let b = words(twin);
    let top = |f: &[f64]| f.iter().copied().fold(0.0, f64::max);
    assert!(top(&a) <= top(&b), "{what}: F words {a:?} and {b:?}");
    now
}

fn block() -> Value {
    json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } })
}

fn face(extra: Value) -> Value {
    let mut job = json!({ "name": "F", "tool": CUTTER, "top_z": 20.0, "final_z": 19.0, "stepdown": 0.5, "stepover": 6.0 });
    job.as_object_mut().expect("job").extend(extra.as_object().expect("extra").clone());
    job
}

#[test]
fn a_move_between_setups_and_an_edit_of_each_row() {
    let rows = |mild, stainless| tool(CUTTER, &[("unknown", 4000.0, 400.0), ("mild_steel", 4000.0, mild), ("stainless_304", 2000.0, stainless)]);
    let now = against_the_twin(
        "move",
        &[
            ("add_tool", json!({ "catalog": CUTTER })),
            ("edit_tool", rows(800.0, 150.0)),
            ("add_setup", json!({ "name": "SECOND" })),
            ("set_stock", block()),
            ("set_stock_material", json!({ "material": "stainless_304" })),
            ("add_setup", json!({ "name": "ONE" })),
            ("set_stock", block()),
            ("set_stock_material", json!({ "material": "mild_steel" })),
            ("face_to_size", face(json!({ "plunge_feed": 10.0 }))),
            ("edit_tool", rows(400.0, 150.0)),
            ("set_operation_setup", json!({ "operation": "F", "setup": "SECOND" })),
            ("edit_tool", rows(400.0, 350.0)),
        ],
    );
    assert_eq!(now, [(350.0, 10.0)], "the row that is in force");
}

#[test]
fn a_recipe_keeps_the_numbers_and_the_marks() {
    let dir = tmp_dir("recipe");
    let lib = dir.join("recipes.camrecipes").display().to_string();
    let rows = |stainless| tool(CUTTER, &[("unknown", 4000.0, 400.0), ("mild_steel", 2000.0, 150.0), ("stainless_304", 1500.0, stainless)]);
    let now = against_the_twin(
        "recipe",
        &[
            ("add_tool", json!({ "catalog": CUTTER })),
            ("edit_tool", rows(80.0)),
            ("set_stock", block()),
            ("set_stock_material", json!({ "material": "stainless_304" })),
            ("face_to_size", face(json!({ "plunge_feed": 10.0 }))),
            ("edit_tool", rows(40.0)),
            ("save_cut_recipe", json!({ "operation": "F", "name": "R", "library": lib })),
            ("apply_cut_recipe", json!({ "recipe": "R", "name": "G", "library": lib })),
            ("delete_operation", json!({ "name": "F" })),
        ],
    );
    assert_eq!(now, [(40.0, 10.0)], "the recipe has the mark too");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_rows_on_the_two_sides_of_a_posted_digit() {
    let now = against_the_twin(
        "digit",
        &[
            ("add_tool", json!({ "catalog": CUTTER })),
            ("edit_tool", tool(CUTTER, &[("unknown", 4000.0, 400.0), ("mild_steel", 2000.0, 80.499_500_000_2), ("stainless_304", 1500.0, 80.499_499_999_8)])),
            ("set_stock", block()),
            ("set_stock_material", json!({ "material": "stainless_304" })),
            ("face_to_size", face(json!({ "plunge_feed": 10.0 }))),
            ("edit_tool", tool(CUTTER, &[("unknown", 4000.0, 400.0), ("mild_steel", 2000.0, 80.499_500_000_2), ("stainless_304", 1500.0, 60.0)])),
            ("set_stock_material", json!({ "material": "mild_steel" })),
        ],
    );
    assert_eq!(now[0].0.to_bits(), 80.499_500_000_2_f64.to_bits());
}

/// A given feed has no mark, and a new Face without feeds has them as a face to size has (#9696).
#[test]
fn only_a_feed_that_nobody_gave_has_the_mark() {
    let mut c = Client::new();
    for (catalog, name) in [("EM-0400-2FL", "SMALL"), (CUTTER, "MILL")] {
        c.ok("add_tool", json!({ "catalog": catalog, "name": name }));
        c.ok("edit_tool", json!({ "name": name, "patch": { "rpm": 4000.0, "feed": 400.0 } }));
    }
    c.ok("set_stock", block());
    c.ok("add_operation", json!({ "kind": "Face", "tool": "MILL", "source": "stock", "name": "B", "params": { "feed": 400.0, "plunge_feed": 100.0 } }));
    assert!(!file(&mut c, "marks-none").contains("open_feeds"));
    c.ok("face_to_size", face(json!({ "tool": "MILL", "feed": 200.0, "plunge_feed": 50.0 })));
    assert!(!file(&mut c, "marks-given").contains("open_feeds"));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "MILL", "source": "stock", "name": "A" }));
    assert_eq!(file(&mut c, "marks-new").matches("open_feeds").count(), 1);
}

/// A mark that a file has beside given feeds can lower them and never raise them.
#[test]
fn a_wrong_mark_in_a_file_only_lowers() {
    let mut c = Client::new();
    c.ok("add_tool", json!({ "catalog": CUTTER }));
    c.ok("edit_tool", tool(CUTTER, &[("unknown", 4000.0, 400.0)]));
    c.ok("set_stock", block());
    c.ok("face_to_size", face(json!({ "feed": 200.0, "plunge_feed": 50.0 })));
    let mut doc: Value = serde_json::from_str(&file(&mut c, "wrong")).expect("json");
    for op in doc["entities"].as_array_mut().expect("entities").iter_mut().filter_map(|e| e["operation"].as_object_mut()) {
        op.insert("open_feeds".into(), json!({ "feed": true, "plunge_feed": true }));
    }
    let dir = tmp_dir("wrong-open");
    let at = dir.join("job.camproj");
    std::fs::write(&at, doc.to_string()).expect("write");
    let mut c = Client::new();
    c.ok("open_project", json!({ "path": at.display().to_string() }));
    for (feed, want) in [(400.0, (200.0, 50.0)), (800.0, (200.0, 50.0)), (100.0, (100.0, 25.0)), (900.0, (200.0, 50.0))] {
        c.ok("edit_tool", tool(CUTTER, &[("unknown", 4000.0, feed)]));
        assert_eq!(runs(&mut c), [want], "{feed}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The machine holds a speed, and the edit of the tool is judged with the feed that will run on
/// it: F560 at 10000 rpm is 0.028 mm a tooth, and the table has 0.025. A lower feed goes in.
#[test]
fn a_held_speed_is_judged_with_the_feed_that_will_run() {
    let mut c = Client::new();
    c.ok("load_machine", json!({ "builtin": "Tormach 770MX (ML)" }));
    c.ok("set_stock", block());
    c.ok("set_stock_material", json!({ "material": "aluminium_6061" }));
    let mill = json!({
        "kind": "end_mill", "diameter": 3.0, "corner_r": 0.0, "tip_angle": 0.0, "pitch": 0.0, "nose_radius": 0.0, "width": 0.0,
        "flute_len": 9.0, "shank_d": 4.0, "shank_len": 40.0, "holder_d": 44.0, "holder_len": 35.0, "material_group": "aluminum",
        "rpm": 8000.0, "feed": 400.0, "tool_material": "carbide", "flutes": 2
    });
    c.ok("add_tool", json!({ "name": "T", "definition": mill }));
    c.ok("face_to_size", face(json!({ "tool": "T", "stepover": 2.0, "plunge_feed": 10.0 })));
    let why = c.refused("edit_tool", json!({ "name": "T", "patch": { "rpm": 12_000.0, "feed": 560.0 } }));
    assert!(why.contains("runs 560 at the held 10000 rpm"), "{why}");
    c.ok("edit_tool", json!({ "name": "T", "patch": { "rpm": 12_000.0, "feed": 450.0 } }));
    assert_eq!(runs(&mut c), [(450.0, 10.0)]);
}
