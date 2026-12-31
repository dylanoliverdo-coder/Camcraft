//! The checks of a new tool's draft that the guided builder had (D15): they
//! stand in the tool library's editor now.
//! Gate map: covers ui::egui_app::tool_library_dialog (leave).
//! Provenance: our own tests; no vendor material.

use camcraft_app::machine;
use camcraft_app::tools::ToolKind;
use egui_kittest::kittest::NodeT;

use super::super::tool_library_editor::{click_window_button, draft, library_window};
use super::super::*;
use crate::egui_app::tool_library_dialog::leave::UNAVAILABLE_TYPE;

type H = Harness<'static, ShellUi>;

fn new_tool() -> H {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::actions::begin_new_tool(&mut h.state_mut().state);
    h.run_steps(3);
    assert!(h.state().state.library_draft_is_new());
    h
}

fn add_is_shut(h: &H) -> bool {
    library_window(h).get_by_label("Add tool").accesskit_node().is_disabled()
}

/// The machine goes while the draft of its nozzle is open: the draft stays as
/// it is, Add is shut with the reason, and a kind that fits opens it again.
#[test]
fn a_draft_of_a_kind_that_no_machine_takes_stays_and_is_not_added() {
    let mut h = new_tool();
    let blank = machine::draft::MachineDraft::blank(machine::Kind::Waterjet);
    let mounted = machine::parse_mch(&blank.value().to_string()).expect("a waterjet");
    h.state_mut().state.run(CommandKind::EditMachineApply { path: "waterjet.mch".into(), machine: Box::new(mounted) });
    h.run_steps(3);
    let kind = |k: ToolKind| crate::state::ToolUi::from_tool("Nozzle", &camcraft_app::tools::Tool { kind: k, ..camcraft_app::tools::catalog()[0].1.clone() }, false).kind;
    {
        let editor = h.state_mut().state.tool_library.as_mut().and_then(|v| v.editor.as_mut()).expect("the editor");
        (editor.draft.name, editor.draft.kind, editor.draft.diameter, editor.draft.rpm) = ("Nozzle".into(), kind(ToolKind::Waterjet), 1.25, 0.0);
    }
    h.run_steps(3);
    assert!(!add_is_shut(&h), "the waterjet takes a nozzle");
    let nozzle = draft(&mut h).clone();
    h.state_mut().state.run(CommandKind::ClearMachine);
    h.run_steps(3);
    assert!(!crate::machine_modes::tool_kind_offered(&h.state().state.world, ToolKind::Waterjet), "no machine takes the nozzle now");
    assert!(add_is_shut(&h), "Add is shut");
    // The footer has room for the sentence on a wide screen only.
    let middle = library_window(&h).rect().center().y;
    assert!(library_window(&h).query_all_by_label_contains(UNAVAILABLE_TYPE).any(|n| n.rect().bottom() < middle), "the page says why");
    assert_eq!(*draft(&mut h), nozzle, "the draft is as it was");
    let tools = h.state().state.tool_names().len();
    click_window_button(&mut h, "Add tool");
    assert_eq!(h.state().state.tool_names().len(), tools);
    (draft(&mut h).kind, draft(&mut h).rpm) = (kind(ToolKind::EndMill), 10_000.0);
    h.run_steps(3);
    assert!(!add_is_shut(&h), "{:?}", crate::egui_app::tool_library_dialog::leave::new_refusal(&h.state().state));
}

/// Numbers that make no tool shut "Add tool", with the reason beside it.
#[test]
fn a_new_tool_with_refused_numbers_is_not_added() {
    let mut h = new_tool();
    for (what, set) in [("diameter 0", (|d| d.diameter = 0.0) as fn(&mut crate::state::ToolUi)), ("flute length", |d| (d.diameter, d.flute_len) = (6.0, -1.0))] {
        set(draft(&mut h));
        h.run_steps(3);
        assert!(add_is_shut(&h), "{what}: Add is shut");
        assert!(library_window(&h).query_all_by_label_contains(what).next().is_some(), "{what}: the page says why");
        let tools = h.state().state.tool_names().len();
        click_window_button(&mut h, "Add tool");
        assert_eq!(h.state().state.tool_names().len(), tools, "{what}");
    }
    draft(&mut h).flute_len = 12.0;
    h.run_steps(3);
    assert!(!add_is_shut(&h), "numbers of a tool open it again");
}

/// The machine goes in the frame of the click on "Add tool": the nozzle is
/// refused by the command, and the draft stays.
#[test]
fn a_machine_that_goes_with_the_click_adds_no_tool() {
    let mut h = new_tool();
    let blank = machine::draft::MachineDraft::blank(machine::Kind::Waterjet);
    let mounted = machine::parse_mch(&blank.value().to_string()).expect("a waterjet");
    h.state_mut().state.run(CommandKind::EditMachineApply { path: "waterjet.mch".into(), machine: Box::new(mounted) });
    let nozzle = camcraft_app::tools::Tool { kind: ToolKind::Waterjet, diameter: 1.25, rpm: 0.0, ..camcraft_app::tools::catalog()[0].1.clone() };
    h.run_steps(3);
    let tools = h.state().state.tool_names().len();
    let add = CommandKind::ApplyLibraryTool { name: "Nozzle".into(), steps: vec![CommandKind::AddTool { name: "Nozzle".into(), tool: nozzle.clone() }] };
    h.state_mut().state.pending.extend([CommandKind::ClearMachine, add]);
    h.run_steps(3);
    assert_eq!(h.state().state.tool_names().len(), tools, "{}", *h.state().state.status);
    assert!(h.state().state.error_for(crate::state::ErrorScope::Tool).is_some_and(|m| m.contains(UNAVAILABLE_TYPE)));
    assert!(h.state().state.library_draft_is_new(), "the draft stays");
}
