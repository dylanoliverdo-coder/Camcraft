//! #6889: the Recipes tab's "Suggest" and the MCP `suggest_cutting_data`
//! tool answer with the same numbers for one tool, one material and one
//! machine. The UI side drives the window (the catalog tool as the
//! catalog states it, the document's material, the Suggest menu); the MCP
//! side drives the server in-process over its JSON-RPC handler, the
//! pattern of `crates/app/tests/mcp_cutting.rs`. Both sides read the
//! machine the document answers to through the app - with no machine
//! mounted, the default machine file states the limits - so the clamp
//! each suggestion applies is the same clamp.
//! Gate map: covers ui::egui_app::tool_library_dialog, app::cutting, app::mcp.
//! Provenance: our own structural test over the AccessKit tree and the
//! MCP handler; no HSMWorks material involved.

use crate::egui_app::tests::tool_library_editor::{click_window_button, draft, open_in_window};
use crate::egui_app::tests::tool_library_recipes::{pick_from_menu, set_material};
use crate::egui_app::tests::{rack, shell_harness};
use crate::egui_app::tool_library_dialog::recipes_actions::SUGGEST;
use crate::egui_app::tool_library_dialog::recipes_tab::{STAR, TAB};
use crate::state::UiTarget;
use camcraft_app::mcp::Server;
use camcraft_app::tools::WorkMaterial;
use serde_json::{Value, json};

/// The MCP server driven in-process: one JSON-RPC request per call.
struct Client {
    server: Server,
    next: i64,
}

impl Client {
    fn new() -> Self {
        let mut c = Self { server: Server::new(), next: 1 };
        c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
        c
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.server.handle(&msg).expect("a request gets a response")
    }

    fn ok(&mut self, name: &str, args: Value) -> Value {
        let reply = self.request("tools/call", json!({ "name": name, "arguments": args }));
        let result = &reply["result"];
        assert!(result.is_object(), "{name} answers with a result: {reply}");
        assert!(result["isError"] != json!(true), "{name} refused: {result}");
        result["structuredContent"].clone()
    }
}

#[test]
fn the_ui_suggest_and_the_mcp_suggest_answer_with_one_number_set() {
    // The UI side: the catalog tool lands as the catalog states it (an
    // end mill, carbide, two flutes), the material is stated, and the
    // Suggest menu fills the row.
    let mut h = shell_harness();
    h.run_steps(2);
    rack(&mut h.state_mut().state, &["EM-0400-2FL"]);
    h.run_steps(2);
    let name = "EM-0400-2FL".to_owned();
    set_material(&mut h, Some(WorkMaterial::Aluminium6061));
    crate::actions::target(&mut h.state_mut().state, UiTarget::Tool(name.clone()));
    h.run_steps(3);
    open_in_window(&mut h, &name);
    click_window_button(&mut h, TAB);
    pick_from_menu(&mut h, SUGGEST, &format!("{STAR} {}", WorkMaterial::Aluminium6061.label()));
    let rows = draft(&mut h).cutting.clone();
    let row = rows
        .iter()
        .find(|r| r.material == Some(WorkMaterial::Aluminium6061) && !r.is_recipe())
        .copied()
        .unwrap_or_else(|| panic!("Suggest filled the row: {}", h.state().state.status));

    // The MCP side: the same catalog tool, the same material, one Face
    // operation, over the server's own handler.
    let mut c = Client::new();
    c.ok("set_stock", json!({ "box": { "dx": 60.0, "dy": 60.0, "dz": 20.0 } }));
    c.ok("add_tool", json!({ "catalog": "EM-0400-2FL" }));
    c.ok("add_operation", json!({ "kind": "Face", "tool": "EM-0400-2FL" }));
    c.ok("set_work_material", json!({ "material": "aluminium_6061" }));
    let sug = c.ok("suggest_cutting_data", json!({ "operation": "Face1" }));

    assert_eq!(sug["material"], json!("aluminium_6061"), "{sug}");
    let (rpm, feed) = (sug["rpm"].as_f64().unwrap_or(0.0), sug["feed"].as_f64().unwrap_or(0.0));
    assert!(rpm > 0.0 && feed > 0.0, "{sug}");
    assert_eq!((row.rpm, row.feed), (rpm, feed), "the window and the server answer with one number set");
}