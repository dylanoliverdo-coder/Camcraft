//! #4303: the 2D Contour finish sequence and finish feed over MCP:
//! discovery, create, merge-patch update, `null` removal and refusals.
//! Provenance: our own operation and its MCP patch contract (RFC 7396).
//!
//! Gate map: covers app::mcp (list_operation_types, add_operation, edit_operation).

use super::Client;
use serde_json::{Value, json};

fn contour(c: &mut Client) -> Value {
    c.ok("get_job", json!({}))["operations"][0]["params"]["contour"].clone()
}

#[test]
fn discovery_lists_the_optional_finish_fields() {
    let mut c = Client::new();
    let kinds = c.ok("list_operation_types", json!({}));
    let text = kinds.to_string();
    let contour = kinds
        .as_array()
        .or_else(|| kinds["kinds"].as_array())
        .and_then(|ks| ks.iter().find(|k| k.to_string().contains("\"contour\"")))
        .unwrap_or_else(|| panic!("no contour kind: {text}"));
    let field = |name: &str| {
        contour["fields"]
            .as_array()
            .and_then(|fs| fs.iter().find(|f| f["name"] == name))
            .cloned()
            .unwrap_or_else(|| panic!("no {name} field: {contour}"))
    };
    // The #3449 field tracer lists each optional key, with its shape.
    let finish = field("finish");
    assert_eq!(finish["type"], "object");
    assert_eq!(finish["default"], Value::Null);
    assert_eq!(finish["optional"], true);
    let shape = finish["shape"].as_str().unwrap_or_default();
    for key in ["allowance", "passes", "spring_passes"] {
        assert!(shape.contains(key), "{key} missing from the shape: {finish}");
    }
    let feed = field("finish_feed");
    assert_eq!(feed["type"], "number");
    assert_eq!(feed["default"], Value::Null);
    assert_eq!(feed["optional"], true);
}

#[test]
fn create_update_and_remove_the_finish_records() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 50.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok(
        "add_operation",
        json!({ "kind": "2D Contour", "tool": "EM-0600-4FL", "name": "C1", "params": {
            "finish": { "allowance": 0.3, "passes": 2, "spring_passes": 1 },
            "finish_feed": 600.0
        } }),
    );
    let p = contour(&mut c);
    assert_eq!(p["finish"], json!({ "allowance": 0.3, "passes": 2, "spring_passes": 1 }), "{p}");
    assert_eq!(p["finish_feed"], json!(600.0), "{p}");

    // A merge patch of one key keeps the other keys of the record.
    c.ok("edit_operation", json!({ "name": "C1", "params": { "finish": { "passes": 3 } } }));
    let p = contour(&mut c);
    assert_eq!(p["finish"], json!({ "allowance": 0.3, "passes": 3, "spring_passes": 1 }), "{p}");
    // An omitted field keeps its value.
    c.ok("edit_operation", json!({ "name": "C1", "params": { "stepdown": 2.0 } }));
    let p = contour(&mut c);
    assert_eq!(p["finish"]["passes"], json!(3), "{p}");
    assert_eq!(p["finish_feed"], json!(600.0), "{p}");
    // `null` removes one record and keeps the other.
    c.ok("edit_operation", json!({ "name": "C1", "params": { "finish_feed": null } }));
    let p = contour(&mut c);
    assert!(p.get("finish_feed").is_none() && p["finish"]["passes"] == json!(3), "{p}");
    c.ok("edit_operation", json!({ "name": "C1", "params": { "finish": null } }));
    let p = contour(&mut c);
    assert!(p.get("finish").is_none(), "{p}");
    // An empty object enables the sequence at its defaults.
    c.ok("edit_operation", json!({ "name": "C1", "params": { "finish": {} } }));
    let p = contour(&mut c);
    assert_eq!(p["finish"], json!({ "allowance": 0.25, "passes": 1, "spring_passes": 0 }), "{p}");
    // Undo walks the same commands back.
    c.ok("undo", json!({}));
    assert!(contour(&mut c).get("finish").is_none());
}

#[test]
fn bad_finish_values_are_refused_by_name_without_mutation() {
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 50.0, "dz": 10.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0600-4FL" }));
    c.ok("add_operation", json!({ "kind": "2D Contour", "tool": "EM-0600-4FL", "name": "C1" }));
    let before = c.ok("get_job", json!({}));
    for (patch, word) in [
        (json!({ "finish": { "passes": 0 } }), "finishing passes"),
        (json!({ "finish": { "passes": 65 } }), "finishing passes"),
        (json!({ "finish": { "spring_passes": 5 } }), "spring passes"),
        (json!({ "finish": { "allowance": -0.1 } }), "finish allowance"),
        (json!({ "finish_feed": 0.0 }), "finish feed"),
        (json!({ "finish": { "stock": 1.0 } }), "stock"),
    ] {
        let message = c.refused("edit_operation", json!({ "name": "C1", "params": patch.clone() }));
        assert!(message.contains(word), "{patch}: {message}");
        assert_eq!(c.ok("get_job", json!({})), before, "{patch} changed the job");
        let add = json!({ "kind": "2D Contour", "tool": "EM-0600-4FL", "name": "C2", "params": patch.clone() });
        let message = c.refused("add_operation", add);
        assert!(message.contains(word), "add {patch}: {message}");
    }
}
