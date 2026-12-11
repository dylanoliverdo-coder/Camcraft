//! MCP `add_tool` says so by name when an agent swaps its two arguments (lead H2):
//! `catalog` holds the agent's own name for the tool and `name` holds the
//! catalog entry. Provenance: our own calls to the server; no part data.
//!
//! Gate map: covers app::mcp (edit::add_tool).

use serde_json::{Value, json};

use camcraft_app::mcp::Server;

fn call(server: &mut Server, id: i64, name: &str, args: Value) -> Result<Value, String> {
    let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let reply = server.handle(&msg).expect("a response");
    let result = &reply["result"];
    if result["isError"] == json!(true) {
        Err(result["content"][0]["text"].as_str().unwrap_or_default().to_owned())
    } else {
        Ok(result["structuredContent"].clone())
    }
}

#[test]
fn add_tool_names_the_catalog_entry_found_in_name() {
    let mut s = Server::new();
    let cat = call(&mut s, 1, "list_tool_catalog", json!({})).expect("catalog");
    let entry = cat["tools"][0]["name"].as_str().expect("a catalog entry").to_owned();

    // Swapped: the catalog entry is in `name`.
    let err = call(&mut s, 2, "add_tool", json!({ "catalog": "my 4mm end mill", "name": entry })).expect_err("refused");
    assert!(err.contains("'my 4mm end mill' is not a catalog entry"), "{err}");
    assert!(err.contains(&format!("'{entry}' in \"name\" is")), "{err}");
    assert!(err.contains("put it in \"catalog\""), "{err}");

    // Neither argument is an entry: the old refusal, unchanged.
    let err = call(&mut s, 3, "add_tool", json!({ "catalog": "my 4mm end mill", "name": "also mine" })).expect_err("refused");
    assert!(err.contains("no catalog tool named 'my 4mm end mill'"), "{err}");
    assert!(!err.contains("in \"name\" is"), "{err}");

    // The right way round still adds the tool, under the agent's name.
    let added = call(&mut s, 4, "add_tool", json!({ "catalog": entry, "name": "my 4mm end mill" })).expect("added");
    let job = call(&mut s, 5, "get_job", json!({})).expect("job");
    let names: Vec<&str> = job["tools"].as_array().expect("tools").iter().filter_map(|t| t["name"].as_str()).collect();
    assert_eq!(names, vec!["my 4mm end mill"], "{added} {job}");
}
