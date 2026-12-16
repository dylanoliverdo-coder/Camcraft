//! #541: the Sinker Burn driven over MCP with the GUI commands; a depth
//! past the floor datum is refused by name and recorded as one undo step
//! (#6876), and the milling post refuses the burn (#1131).
//! Provenance: our own SYNTHETIC fixtures, over the public MCP surface.

use super::*;

#[test]
fn the_sinker_burn_is_driven_over_mcp_with_the_gui_commands() {
    use camcraft_app::mcp::Server;
    use serde_json::{json, Value};
    fn call(s: &mut Server, id: &mut i64, name: &str, args: Value) -> Value {
        *id += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": *id, "method": "tools/call", "params": { "name": name, "arguments": args } });
        let reply = s.handle(&msg).expect("a request gets a response");
        let result = &reply["result"];
        assert_ne!(result["isError"], json!(true), "{name} refused: {}", result["content"][0]["text"]);
        result["structuredContent"].clone()
    }
    let mch = std::env::temp_dir().join(format!("camcraft-541-{}.mch", std::process::id()));
    std::fs::write(&mch, sinker_machine()).expect("write the machine");
    let (mut s, mut id) = (Server::new(), 0);
    let _ = s.handle(&json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {} }));
    call(&mut s, &mut id, "set_stock", json!({ "box": { "dx": 60, "dy": 60, "dz": 20 } }));
    call(&mut s, &mut id, "load_machine", json!({ "path": mch.display().to_string() }));
    let _ = std::fs::remove_file(&mch);
    let def = project::tool_to_json(&electrode());
    call(&mut s, &mut id, "add_tool", json!({ "name": ELECTRODE, "definition": def, "holder": "none" }));
    let params = json!({ "depth": 6, "condition": "S1", "top_z": { "reference": "fixed", "offset": 20 }, "floor_z": { "reference": "fixed", "offset": 14 } });
    call(&mut s, &mut id, "add_operation", json!({ "kind": "Sinker Burn", "tool": ELECTRODE, "source": "stock", "name": "Burn1", "params": params }));
    call(&mut s, &mut id, "generate", json!({ "name": "Burn1" }));
    // Deeper than the floor datum: the edit lands (one undo step), the
    // generation refuses by name.
    call(&mut s, &mut id, "edit_operation", json!({ "name": "Burn1", "params": { "depth": 6.5 } }));
    id += 1;
    let reply = s
        .handle(&json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": "generate", "arguments": { "name": "Burn1" } } }))
        .expect("a response");
    let text = reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned();
    assert_eq!(reply["result"]["isError"], json!(true), "{reply}");
    assert!(text.contains("past the cavity floor datum"), "{text}");
    // #6876: the refusal is recorded as one undo step; the next takes the edit back.
    call(&mut s, &mut id, "undo", json!({}));
    call(&mut s, &mut id, "undo", json!({}));
    call(&mut s, &mut id, "generate", json!({ "name": "Burn1" }));
    // The review of #1131: the document's built-in milling post does not
    // serve a sinker (#1232's door, since #542 ships the sinker post), so
    // the post tool refuses the burn by name and writes no file.
    let nc = std::env::temp_dir().join(format!("camcraft-1131-mcp-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&nc);
    id += 1;
    let args = json!({ "output": nc.display().to_string() });
    let reply = s
        .handle(&json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": "post", "arguments": args } }))
        .expect("a response");
    let text = reply["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned();
    assert_eq!(reply["result"]["isError"], json!(true), "{reply}");
    assert!(text.contains("does not serve") && text.contains("a sinker EDM machine") && text.contains("Burn1"), "{text}");
    assert!(!nc.exists(), "the refused post wrote {}", nc.display());
}
