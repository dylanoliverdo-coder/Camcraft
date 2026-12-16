//! #5857: the 2D Pocket's rest group is a typed edit, not a merge into the
//! project encoding. An omitted key keeps its value, a stated value sets
//! it (a default too), `null` resets a key to the default that
//! `list_operation_types` lists, `"rest": null` turns the group off, and a
//! group turned on starts from the same defaults as the page's switch. A
//! key or a word the group does not take is refused by name. The edited
//! operation reads back the same after save and reopen, also from a file
//! in the #1489 encoding (no `source` key, absent zeros).
//! Provenance: our own operation and its MCP contract.
//!
//! Gate map: covers app::mcp (edit::rest_patch, add_operation,
//! edit_operation, list_operation_types), app::operation::rest_op::edit.

use super::Client;
use serde_json::{json, Value};
use std::path::PathBuf;

/// A stock-source 2D Pocket "P" on a 4 mm end mill, with `rest`.
fn pocket(rest: Value) -> Client {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 40.0, "dy": 40.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    let mut params = json!({ "top_z": { "reference": "fixed", "offset": 10.0 }, "bottom_z": { "reference": "fixed", "offset": 6.0 } });
    if !rest.is_null() {
        params["rest"] = rest;
    }
    c.ok("add_operation", json!({ "kind": "Pocket", "tool": "EM-0400-2FL", "name": "P", "params": params }));
    c
}

fn params(c: &mut Client) -> Value {
    c.ok("get_job", json!({}))["operations"][0]["params"].clone()
}

/// The group as the file spells it, `source` stated even at its default.
fn rest(c: &mut Client) -> Value {
    let mut r = params(c)["pocket"]["rest"].clone();
    if r.is_object() && r.get("source").is_none() {
        r["source"] = json!("entered_tool");
    }
    r
}

fn group(source: &str, d: f64, corner: f64, left: f64, allowance: f64) -> Value {
    json!({ "source": source, "previous_tool_diameter": d, "previous_corner_radius": corner, "previous_stock_to_leave": left, "allowance": allowance })
}

fn edit(c: &mut Client, rest: Value) -> Value {
    c.ok("edit_operation", json!({ "name": "P", "params": { "rest": rest } }))
}

#[test]
fn an_omitted_key_keeps_its_value_and_a_stated_default_is_set() {
    let mut c = pocket(json!({ "source": "previous_operations", "previous_tool_diameter": 10.0, "allowance": 0.3 }));
    assert_eq!(rest(&mut c), group("previous_operations", 10.0, 0.0, 0.0, 0.3), "add_operation keeps the stated keys");
    edit(&mut c, json!({ "allowance": 0.5 }));
    assert_eq!(rest(&mut c), group("previous_operations", 10.0, 0.0, 0.0, 0.5), "only the allowance changes");
    c.ok("edit_operation", json!({ "name": "P", "params": { "feed": 900.0 } }));
    assert_eq!(rest(&mut c), group("previous_operations", 10.0, 0.0, 0.0, 0.5), "a patch without rest keeps the group");
    // Every key at its stated default, the source the file never writes included.
    edit(&mut c, json!({ "source": "entered_tool", "previous_corner_radius": 0.0, "previous_stock_to_leave": 0.0, "allowance": 0.0 }));
    assert_eq!(rest(&mut c), group("entered_tool", 10.0, 0.0, 0.0, 0.0));
    assert!(params(&mut c)["pocket"]["rest"].get("source").is_none(), "the compact file still skips the default");
}

#[test]
fn a_change_of_source_keeps_the_previous_tool() {
    let mut c = pocket(group("entered_tool", 10.0, 1.0, 0.2, 0.1));
    edit(&mut c, json!({ "source": "previous_operations" }));
    assert_eq!(rest(&mut c), group("previous_operations", 10.0, 1.0, 0.2, 0.1));
    edit(&mut c, json!({ "source": "entered_tool" }));
    assert_eq!(rest(&mut c), group("entered_tool", 10.0, 1.0, 0.2, 0.1), "back on the entered tool, nothing lost");
    c.ok("undo", json!({}));
    assert_eq!(rest(&mut c), group("previous_operations", 10.0, 1.0, 0.2, 0.1), "each edit is one undo step");
}

#[test]
fn null_resets_a_key_and_turns_the_group_off_and_on() {
    let mut c = pocket(group("previous_operations", 10.0, 1.0, 0.2, 0.1));
    // The previous tool resets to twice this 4 mm tool, as the page seeds it.
    edit(&mut c, json!({ "source": null, "previous_tool_diameter": null }));
    assert_eq!(rest(&mut c), group("entered_tool", 8.0, 1.0, 0.2, 0.1));
    edit(&mut c, json!({ "previous_corner_radius": null, "previous_stock_to_leave": null, "allowance": null }));
    assert_eq!(rest(&mut c), group("entered_tool", 8.0, 0.0, 0.0, 0.0));
    edit(&mut c, Value::Null);
    assert_eq!(rest(&mut c), Value::Null, "null turns rest machining off");
    edit(&mut c, json!({}));
    assert_eq!(rest(&mut c), group("entered_tool", 8.0, 0.0, 0.0, 0.0), "on again, from the defaults");
    edit(&mut c, Value::Null);
    edit(&mut c, json!({ "allowance": 0.4 }));
    assert_eq!(rest(&mut c), group("entered_tool", 8.0, 0.0, 0.0, 0.4), "one key turns it on over the defaults");
}

#[test]
fn a_key_or_word_the_group_does_not_take_is_refused_by_name() {
    let mut c = pocket(group("entered_tool", 10.0, 0.0, 0.0, 0.0));
    let before = params(&mut c);
    for (bad, said) in [
        (json!({ "previous_tool_dia": 9.0 }), "unknown field rest.previous_tool_dia - a pocket operation has no field \"rest.previous_tool_dia\"; the rest group takes: source, previous_tool_diameter, previous_corner_radius, previous_stock_to_leave, allowance"),
        (json!({ "source": "entered_tool", "sorce": "previous_operations" }), "unknown field rest.sorce"),
        (json!({ "source": "guess" }), "rest.source - \"guess\" is not one of entered_tool|previous_operations; null resets it to entered_tool"),
        (json!({ "allowance": "a lot" }), "rest.allowance - \"a lot\" is not a number (mm); null resets it to its default"),
        (json!(5), "rest - 5 is not a rest group: give an object of its fields, or null to turn rest machining off"),
    ] {
        let why = c.refused("edit_operation", json!({ "name": "P", "params": { "rest": bad } }));
        assert!(why.contains(said), "{bad}: {why}");
        assert_eq!(params(&mut c), before, "{bad}: a refused edit changes nothing");
    }
    let why = c.refused("add_operation", json!({ "kind": "Pocket", "tool": "EM-0400-2FL", "name": "Q", "params": { "rest": { "alowance": 0.1 } } }));
    assert!(why.contains("unknown field rest.alowance"), "add_operation reads the same group: {why}");
}

/// Done means: every advertised key can be set and reset.
#[test]
fn every_listed_key_of_the_group_can_be_set_and_reset() {
    let mut c = pocket(Value::Null);
    let kinds = c.ok("list_operation_types", json!({ "kind": "pocket" }));
    let fields = kinds["kinds"][0]["fields"].as_array().cloned().unwrap_or_default();
    let row = fields.iter().find(|f| f["name"] == "rest").cloned().unwrap_or_default();
    let defaults = row["defaults"].as_object().cloned().unwrap_or_default();
    let shape = row["shape"].as_str().unwrap_or_default().to_owned();
    assert!(row["edit"].as_str().is_some_and(|e| e.contains("null resets the key to its default")), "{row}");
    let listed: Vec<&str> = shape.trim_matches(['{', '}']).split(", ").filter_map(|k| k.split(['?', ':']).next()).collect();
    let mut keys: Vec<&str> = defaults.keys().map(String::as_str).collect();
    let (mut a, mut b) = (listed.clone(), keys.clone());
    a.sort_unstable();
    b.sort_unstable();
    assert_eq!(a, b, "the defaults name the keys of the shape: {row}");
    assert_eq!(defaults["source"], json!("entered_tool"), "{row}");
    keys.retain(|k| *k != "source");
    for word in ["entered_tool", "previous_operations"] {
        assert!(shape.contains(word), "{shape}");
        edit(&mut c, json!({ "source": word }));
        assert_eq!(rest(&mut c)["source"], json!(word));
    }
    edit(&mut c, json!({ "source": null }));
    assert_eq!(rest(&mut c)["source"], defaults["source"]);
    for key in keys {
        let set = if key == "previous_tool_diameter" { 12.0 } else { 0.5 };
        edit(&mut c, json!({ key: set }));
        assert_eq!(rest(&mut c)[key], json!(set), "{key} set");
        edit(&mut c, json!({ key: null }));
        let want = defaults[key].as_f64().unwrap_or(8.0);
        assert_eq!(rest(&mut c)[key], json!(want), "{key} reset to its listed default");
    }
}

fn file(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("camcraft-5857-{tag}-{}.camproj", std::process::id()))
}

fn reopened(c: &mut Client, tag: &str) -> Value {
    let path = file(tag);
    c.ok("save_project", json!({ "path": path.display().to_string(), "overwrite": true }));
    let mut back = Client::new();
    back.ok("open_project", json!({ "path": path.display().to_string() }));
    let _ = std::fs::remove_file(&path);
    params(&mut back)
}

#[test]
fn the_edited_operation_reads_the_same_after_save_and_reopen() {
    let mut c = pocket(group("previous_operations", 10.0, 1.0, 0.2, 0.1));
    edit(&mut c, json!({ "source": "entered_tool", "allowance": null }));
    let before = params(&mut c);
    assert_eq!(reopened(&mut c, "edited"), before, "entered tool, an explicit default and a reset");
    edit(&mut c, json!({ "source": "previous_operations", "previous_tool_diameter": null }));
    let before = params(&mut c);
    assert_eq!(reopened(&mut c, "source"), before, "a changed source");
}

#[test]
fn a_file_in_the_1489_encoding_reads_edits_and_saves_back() {
    let legacy = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pocket_rest_1489.camproj");
    let text = std::fs::read_to_string(&legacy).unwrap_or_default();
    assert!(text.contains("\"previous_tool_diameter\": 10.0") && !text.contains("\"source\""), "the fixture has no source key");
    let mut c = Client::new();
    c.ok("open_project", json!({ "path": legacy.display().to_string() }));
    assert_eq!(rest(&mut c), group("entered_tool", 10.0, 0.0, 0.0, 0.2), "absent keys read their defaults");
    let original = params(&mut c);
    edit(&mut c, json!({ "source": "previous_operations" }));
    edit(&mut c, json!({ "source": "entered_tool" }));
    assert_eq!(params(&mut c), original, "the round trip of the source changes nothing");
    edit(&mut c, json!({ "previous_corner_radius": 1.0 }));
    let before = params(&mut c);
    assert_eq!(rest(&mut c), group("entered_tool", 10.0, 1.0, 0.0, 0.2));
    assert_eq!(reopened(&mut c, "legacy"), before, "saved and reopened");
}

