//! #3425: a Native chat turn sends a system prompt: the shared MCP rules,
//! the rules of the chat (a flat params patch, a source by name, edit and
//! not delete-and-add, ask before a delete) and one context line of the
//! open document. The prompt stays under its cap with a large document,
//! and the wire split gives it to each provider's request.
//! Provenance: our own tests over our own MCP surface.
//! Part of the `mcp_provider` suite (AGENTS.md "New tests join a directory
//! suite"); its Gate map names app::mcp::native_system and app::ai::wire.

use serde_json::{json, Value};

use camcraft_app::ai::wire::{build, split_payload, ChatMessage, ChatRequest};
use camcraft_app::mcp::catalog::RULES;
use camcraft_app::mcp::provider::{document_line, native_context, native_system, Provider, CHAT_RULES, NATIVE_SYSTEM_CAP};
use camcraft_app::mcp::Server;

/// The `get_job` reply of the live server, after `setup` calls.
fn job_after(calls: &[(&str, Value)]) -> Value {
    let mut server = Server::new();
    for (i, (name, args)) in calls.iter().enumerate() {
        let msg = json!({ "jsonrpc": "2.0", "id": i, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = server.handle(&msg).expect("reply");
        assert!(reply["result"]["isError"] != json!(true), "{name}: {reply}");
    }
    let msg = json!({ "jsonrpc": "2.0", "id": 99, "method": "tools/call", "params": { "name": "get_job", "arguments": {} } });
    server.handle(&msg).expect("reply")["result"]["structuredContent"].clone()
}

#[test]
fn the_system_prompt_holds_the_rules_and_the_document_names() {
    let job = job_after(&[
        ("set_stock", json!({ "box": { "dx": 60.0, "dy": 40.0, "dz": 10.0 } })),
        ("add_tool", json!({ "catalog": "EM-0400-2FL" })),
        ("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL" })),
    ]);
    let system = native_system(&job);
    assert!(system.starts_with(RULES), "the shared rules come first");
    assert!(system.contains(CHAT_RULES));
    for want in ["flat \"params\"", "Never wrap them in the kind name", "use edit_operation", "Ask the user before you delete"] {
        assert!(system.contains(want), "{want}: {system}");
    }
    let line = document_line(&job);
    assert!(line.starts_with("Document: units mm"), "{line}");
    assert!(line.contains("tools: EM-0400-2FL"), "{line}");
    assert!(line.contains("operations: Face1 (Face)"), "{line}");
    assert!(system.ends_with(&line));
}

#[test]
fn an_empty_document_says_so() {
    let line = document_line(&job_after(&[]));
    assert_eq!(line, "Document: units mm; no models, tools or operations yet.");
}

#[test]
fn a_large_document_lists_twenty_names_and_stays_under_the_cap() {
    let ops: Vec<Value> = (0..200).map(|i| json!({ "name": format!("Operation number {i} with a long name"), "kind": "Pocket" })).collect();
    let tools: Vec<Value> = (0..200).map(|i| json!({ "name": format!("TOOL-{i:04}-{}", "X".repeat(40)) })).collect();
    let job = json!({ "units": "in", "operations": ops, "tools": tools });
    let line = document_line(&job);
    assert!(line.contains("Operation number 19 with a long name (Pocket)"), "{line}");
    assert!(!line.contains("Operation number 20 "), "{line}");
    assert!(line.contains("and 180 more (see get_job)"), "{line}");
    let system = native_system(&job);
    assert!(system.chars().count() <= NATIVE_SYSTEM_CAP, "{} characters", system.chars().count());
    assert_ends_with_a_whole_document_line(&system);
}

/// The prompt ends with a whole `Document: ...` line: no name is cut.
fn assert_ends_with_a_whole_document_line(system: &str) {
    let line = system.rsplit("\n\n").next().unwrap_or_default();
    assert!(line.starts_with("Document: units "), "{line}");
    assert!(line.ends_with('.'), "the line is cut: {line}");
}

/// #5238 review: long names cannot push the prompt over its cap. Each name
/// is shortened, whole names drop from the end of the last lists, and each
/// list says how many names it does not show.
#[test]
fn long_names_drop_whole_names_and_keep_the_line_whole() {
    let long = |i: usize, what: &str| format!("{what} {i} {}", "W".repeat(200));
    let rows = |what: &str| -> Vec<Value> { (0..30).map(|i| json!({ "name": long(i, what), "kind": "Pocket" })).collect() };
    let job = json!({ "units": "mm", "models": rows("model"), "profiles": rows("profile"), "tools": rows("tool"), "operations": rows("op") });
    let system = native_system(&job);
    assert!(system.chars().count() <= NATIVE_SYSTEM_CAP, "{} characters", system.chars().count());
    assert_ends_with_a_whole_document_line(&system);
    let line = system.rsplit("\n\n").next().unwrap_or_default();
    assert!(line.contains("models: model 0 WWW") && line.contains("W..., model 1 "), "a long name ends in ...: {line}");
    assert!(!line.contains(&"W".repeat(38)), "no name is longer than its 40 characters: {line}");
    assert!(line.contains("model 19 ") && line.contains("tool 19 "), "the first lists keep their twenty names: {line}");
    assert!(!line.contains("op 19 "), "the last list gives up its names first: {line}");
    let ops = line.split("operations: ").nth(1).unwrap_or_default();
    assert!(ops.ends_with(" more (see get_job)."), "the last list says how many names it leaves out: {ops}");
}

#[test]
fn the_wire_split_sends_the_native_system_prompt_to_each_provider() {
    let job = json!({ "units": "mm", "models": [{ "name": "plate" }] });
    let tool = json!({ "name": "get_job", "description": "d", "input_schema": { "type": "object" } });
    let payload = native_context(&job, vec![tool]);
    let (tools, system) = split_payload(&payload);
    assert_eq!(tools.len(), 1);
    let system = system.expect("system prompt");
    assert!(system.contains("models: plate"), "{system}");
    // A payload with tools and no system prompt stays as before.
    assert_eq!(split_payload(&json!({ "tools": [] })).1, None);

    let messages = vec![ChatMessage { role: "user".into(), text: "add a facing operation".into(), image: None, raw: None }];
    for provider in [Provider::Anthropic, Provider::OpenAiChat, Provider::OpenAiResponses, Provider::Gemini] {
        let req = ChatRequest { provider, model: "m-1", system: Some(system.clone()), messages: &messages, tools: &tools, max_tokens: 100 };
        let body = build(&req).expect("request").body.to_string();
        assert!(body.contains("models: plate"), "{provider:?} drops the system prompt: {body}");
    }
}
