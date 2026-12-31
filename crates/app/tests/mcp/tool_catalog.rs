//! #3543: `list_tool_catalog` takes a filter. With no arguments the reply
//! is the whole catalog with definitions, as before; `kind`,
//! `min_diameter` / `max_diameter` and `query` narrow it, and `compact`
//! gives one short row for each tool, so a drill query fits under the AI
//! chat panel's cap of 12,000 characters on one tool reply. A bad filter
//! is refused by name; an unknown kind names the kinds there are.
//! Provenance: our own tests over the MCP tool surface.
//! Part of the `mcp` suite (AGENTS.md "New tests join a directory suite");
//! its Gate map names app::mcp::tool_catalog_tools.

use serde_json::{json, Value};

use camcraft_app::mcp::Server;

/// The AI chat panel's cap on one tool reply (`ai_chat::budget`).
const CHAT_CAP: usize = 12_000;

fn call(server: &mut Server, args: Value) -> (bool, Value) {
    let msg = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "list_tool_catalog", "arguments": args } });
    let reply = server.handle(&msg).expect("a request gets a response");
    let result = &reply["result"];
    let is_err = result["isError"] == json!(true);
    (is_err, if is_err { result["content"][0]["text"].clone() } else { result["structuredContent"].clone() })
}

fn ok(args: Value) -> Value {
    let (err, body) = call(&mut Server::new(), args);
    assert!(!err, "refused: {body}");
    body
}

fn refused(args: Value) -> String {
    let (err, body) = call(&mut Server::new(), args);
    assert!(err, "should refuse, got {body}");
    body.as_str().unwrap_or_default().to_owned()
}

fn names(reply: &Value) -> Vec<String> {
    reply["tools"].as_array().expect("tools").iter().filter_map(|t| t["name"].as_str().map(str::to_owned)).collect()
}

#[test]
fn no_arguments_give_the_whole_catalog_with_definitions() {
    let all = ok(json!({}));
    let n = all["tools"].as_array().expect("tools").len();
    assert!(n > 10, "the catalog has tools");
    assert_eq!(all["count"], json!(n));
    assert_eq!(all["of"], json!(n));
    assert!(all["tools"][0]["definition"]["kind"].is_string(), "{}", all["tools"][0]);
}

#[test]
fn a_compact_drill_query_fits_the_chat_cap_and_holds_the_drills() {
    let drills = ok(json!({ "kind": "drill", "compact": true }));
    let text = drills.to_string();
    assert!(text.chars().count() < CHAT_CAP, "{} characters", text.chars().count());
    assert!(names(&drills).iter().any(|n| n == "DR-0600"), "{text}");
    for t in drills["tools"].as_array().expect("tools") {
        assert_eq!(t["kind"], json!("drill"), "{t}");
        assert!(t["diameter"].as_f64().is_some_and(|d| d > 0.0), "{t}");
        assert!(t.get("definition").is_none(), "a compact row has no definition");
        // #5106 review: each row has the five keys that the docs name.
        for key in ["name", "kind", "diameter", "corner_r", "flutes"] {
            assert!(t.get(key).is_some(), "a compact row has {key}: {t}");
        }
    }
    assert!(drills["count"].as_u64() < drills["of"].as_u64(), "the filter dropped tools");
    // The full rows of the same kind still name each tool with its definition.
    let full = ok(json!({ "kind": "drill" }));
    assert_eq!(names(&full), names(&drills));
    assert_eq!(full["tools"][0]["definition"]["kind"], json!("drill"));
}

#[test]
fn a_diameter_range_and_a_query_narrow_the_list() {
    let range = ok(json!({ "min_diameter": 5.9, "max_diameter": 6.1, "compact": true }));
    assert!(!names(&range).is_empty());
    for t in range["tools"].as_array().expect("tools") {
        let d = t["diameter"].as_f64().expect("diameter");
        assert!((5.9..=6.1).contains(&d), "{t}");
    }
    let query = ok(json!({ "query": "dr-06", "compact": true }));
    assert!(names(&query).iter().all(|n| n.to_lowercase().contains("dr-06")), "{query}");
    assert!(names(&query).iter().any(|n| n == "DR-0600"), "case is ignored: {query}");
    let none = ok(json!({ "query": "no such tool" }));
    assert_eq!(none["count"], json!(0));
}

#[test]
fn a_bad_filter_is_refused_by_name() {
    let kind = refused(json!({ "kind": "spoon" }));
    assert!(kind.contains("no tool of kind \"spoon\"") && kind.contains("drill"), "{kind}");
    let order = refused(json!({ "min_diameter": 8, "max_diameter": 2 }));
    assert!(order.contains("\"min_diameter\" 8 is more than \"max_diameter\" 2"), "{order}");
    let neg = refused(json!({ "max_diameter": -1 }));
    assert!(neg.contains("\"max_diameter\" must be a diameter in mm"), "{neg}");
    let flag = refused(json!({ "compact": "yes" }));
    assert!(flag.contains("\"compact\" must be true or false"), "{flag}");
}
