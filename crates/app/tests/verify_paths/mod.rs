//! #5855: one document asked the same question on the three paths that
//! judge a program - the script's `cam.verify`, the MCP `verify` tool and
//! the post (`cam.post`, the app's own post with its gate). The document
//! is built with the app's commands, saved, and opened by each path, so
//! every path reads the same operations, stamps and suppression.
//! Provenance: our own fixtures; no vendor material consulted.

use camcraft_app::mcp::Server;
use camcraft_app::{project, script};

use flecs_ecs::prelude::World;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn tmp(tag: &str, ext: &str) -> PathBuf {
    let mut p = std::env::temp_dir();
    p.push(format!("camcraft-verify-paths-{tag}-{}.{ext}", std::process::id()));
    let _ = std::fs::remove_file(&p);
    p
}

fn js(p: &Path) -> String {
    json!(p.display().to_string()).to_string()
}

/// The document on disk, as each path opens it.
pub fn saved(world: &World, tag: &str) -> PathBuf {
    let p = tmp(tag, "camproj");
    project::save(world, &p).expect("save the fixture");
    p
}

/// `cam.verify(...names)` on the saved document.
pub fn script_verify(doc: &Path, names: &[&str]) -> Value {
    let args: Vec<String> = names.iter().map(|n| json!(n).to_string()).collect();
    let out = script::run(&format!("cam.load({}); cam.verify({})", js(doc), args.join(", ")));
    assert!(out.ok, "verify is a question, not a refusal: {:?}", out.errors);
    out.result
}

/// `cam.operations()` on the saved document: (name, status) rows.
pub fn script_operations(doc: &Path) -> Vec<(String, String)> {
    let out = script::run(&format!("cam.load({}); cam.operations()", js(doc)));
    assert!(out.ok, "{:?}", out.errors);
    let rows = out.result.as_array().cloned().unwrap_or_default();
    rows.iter()
        .map(|r| (r["name"].as_str().unwrap_or_default().to_owned(), r["status"].as_str().unwrap_or_default().to_owned()))
        .collect()
}

/// `cam.post` of the saved document: the program text, or the refusal.
pub fn script_post(doc: &Path, tag: &str) -> Result<String, String> {
    let nc = tmp(tag, "nc");
    let out = script::run(&format!("cam.load({}); cam.post({{ to: {}, program: true }})", js(doc), js(&nc)));
    let written = nc.exists();
    let _ = std::fs::remove_file(&nc);
    if out.ok {
        Ok(out.result.to_string())
    } else {
        assert!(!written, "a refused post writes nothing");
        Err(out.errors.join("\n"))
    }
}

/// The MCP `verify` tool on the saved document: the report, or the
/// tool error text.
pub fn mcp_verify(doc: &Path, name: Option<&str>) -> Result<Value, String> {
    let mut server = Server::new();
    let mut call = |id: i64, tool: &str, args: Value| {
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": tool, "arguments": args } });
        let reply = server.handle(&msg).expect("a request gets a response");
        let result = reply["result"].clone();
        assert!(result.is_object(), "tools/call answers with a result: {reply}");
        if result["isError"] == json!(true) {
            Err(result["content"][0]["text"].as_str().unwrap_or_default().to_owned())
        } else {
            Ok(result["structuredContent"].clone())
        }
    };
    call(1, "open_project", json!({ "path": doc.display().to_string() })).expect("open the fixture");
    call(2, "verify", name.map_or_else(|| json!({}), |n| json!({ "name": n })))
}

/// The messages of the MCP report's program-gate findings.
pub fn gate_findings(report: &Value) -> Vec<String> {
    let rows = report["findings"].as_array().cloned().unwrap_or_default();
    rows.iter()
        .filter(|f| f["kind"] == json!("post_gate"))
        .filter_map(|f| f["message"].as_str().map(str::to_owned))
        .collect()
}

/// The script report's gate problems.
pub fn gate_problems(report: &Value) -> Vec<String> {
    let rows = report["gate"]["problems"].as_array().cloned().unwrap_or_default();
    rows.iter().filter_map(|p| p.as_str().map(str::to_owned)).collect()
}
