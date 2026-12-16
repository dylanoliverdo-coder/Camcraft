//! #6882: one app seed and one free-name rule for a new operation - the
//! page's quick-add and MCP `add_operation` give the same operation for
//! the same request: the same seed chain (M11.3, #3475, #1531, #890),
//! the same wire condition seed (#535 / #2011), and the same first free
//! name (M9.1) when no name is stated. Structural only: names and
//! parameters, no golden PNG.
//! Provenance: our own shell harness tests over the app's seed chain;
//! specced from the issue's "Done means".

use serde_json::{Value, json};

use super::*;

type Shell = Harness<'static, ShellUi>;

const TOOL: &str = "EM-0600-4FL";

fn kind_idx(label: &str) -> usize {
    camcraft_app::operation::KindInfo::ALL
        .iter()
        .position(|k| k.label == label)
        .unwrap_or_else(|| panic!("the kind '{label}' exists in KindInfo::ALL"))
}

/// The selected operation: its name, its tool and its params, read from
/// the live world.
fn selected_of(h: &Shell) -> (String, String, OpParams) {
    let name = h.state().state.selected_operation().expect("an operation is created and selected");
    let st = &h.state().state;
    let entity = model::find_by_name(&st.world, &name).expect("the operation by name");
    let op = model::operation_of(&st.world, &entity).expect("the operation");
    (name, op.tool.clone(), op.params.clone())
}

fn op_of(h: &Shell, name: &str) -> OpParams {
    let st = &h.state().state;
    let entity = model::find_by_name(&st.world, name).expect("the operation by name");
    model::operation_of(&st.world, &entity).expect("the operation").params.clone()
}

/// Call MCP `add_operation` and answer its structured content.
fn mcp_add(h: &mut Shell, arguments: Value) -> Value {
    let request = json!({
        "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "add_operation", "arguments": arguments },
    });
    let st = &mut h.state_mut().state;
    let answer = camcraft_app::mcp::answer_live(&st.world, &mut st.history, None, &request.to_string());
    let reply: Value = serde_json::from_str(&answer.reply.expect("MCP reply")).expect("JSON");
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    reply["result"]["structuredContent"].clone()
}

/// The page's quick-add for `label`, settled.
fn quick_add(h: &mut Shell, label: &str) {
    let kind = kind_idx(label);
    crate::actions::add_operation(&mut h.state_mut().state, kind);
    h.run_steps(3);
}

/// #6882 Done means, first half: for the same request the page's
/// quick-add and MCP `add_operation` give the same operation - one seed
/// chain and one seed condition behind both doors. Each kind's tool is
/// the one the page picked, so the two requests name one tool.
#[test]
fn the_page_and_mcp_give_the_same_operation_for_a_new_tool() {
    for label in ["2D Pocket", "Slot", "2D Contour", "3D Finish", "Wire Contour"] {
        let wire = label == "Wire Contour";
        // The theme table is process-global; the wire suite's precedent
        // holds the lock across a quick-add, so this one does too.
        let _g = snapshot_guard();
        let mut h = shell_harness();
        h.run();
        if wire {
            // #535: the wire EDM machine and its wire tool, as the
            // machine_wire_edm suite mounts them.
            let machine = camcraft_app::machine::parse_mch(include_str!("../../../../app/tests/edm/wire-iso-fixture.mch")).expect("the fixture parses");
            h.state_mut().state.pending.push_back(CommandKind::EditMachineApply { path: "wire-test.mch".to_owned(), machine: Box::new(machine) });
            h.run();
            h.state_mut().state.pending.push_back(CommandKind::AddTool { name: "EDM-W025".into(), tool: camcraft_app::wire_tools::wire_tool(0.25) });
            h.run_steps(2);
        }
        quick_add(&mut h, label);
        let (ui_name, tool, by_page) = selected_of(&h);
        assert_eq!(ui_name, format!("{label}1"), "the quick-add names by the M9.1 law: {label}");
        let out = mcp_add(&mut h, json!({ "kind": label, "tool": tool, "name": "ByMcp" }));
        assert_eq!(out["operation"].as_str(), Some("ByMcp"), "MCP made the operation: {label}");
        assert_eq!(op_of(&h, "ByMcp"), by_page, "the same request gives the same params: {label}");
    }
}

/// #6882 Done means, second half: one free-name rule - with no name
/// stated, the page's quick-add and MCP `add_operation` give the same
/// name for the same kind.
#[test]
fn the_two_doors_name_a_new_operation_by_one_rule() {
    let mut by_page = shell_harness();
    by_page.run();
    quick_add(&mut by_page, "2D Pocket");
    let (page_name, _, _) = selected_of(&by_page);
    assert_eq!(page_name, "2D Pocket1", "the quick-add names by the M9.1 law");

    let mut by_mcp = shell_harness();
    by_mcp.run();
    let out = mcp_add(&mut by_mcp, json!({ "kind": "2D Pocket", "tool": TOOL }));
    assert_eq!(out["operation"].as_str(), Some("2D Pocket1"), "MCP names by the same rule");
}