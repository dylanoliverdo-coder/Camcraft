//! #221 in the surface: the `SetToolNumber` command kind rides the history
//! (undo / redo walk it, a refused number pushes nothing), and the tool
//! editor's draft shows a tool's own number when it syncs to that tool.
//! Provenance: our own tests over our own command plumbing.

use camcraft_app::model;
use camcraft_app::tools::catalog;

use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0400-2FL";

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn with_tool() -> State {
    let mut state = State::new();
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("catalog tool");
    run(
        &mut state,
        CommandKind::AddTool {
            name: TOOL.to_owned(),
            tool,
        },
    );
    state
}

fn number(state: &State) -> Option<u32> {
    model::find_by_name(&state.world, TOOL).and_then(|e| model::tool_number_of(&state.world, &e))
}

#[test]
fn setting_a_tool_number_is_a_command_with_undo() {
    let mut state = with_tool();
    run(
        &mut state,
        CommandKind::SetToolNumber {
            name: TOOL.to_owned(),
            number: Some(31),
        },
    );
    assert_eq!(number(&state), Some(31));
    assert!(state.status.contains("T31"), "{}", state.status);
    run(&mut state, CommandKind::Undo);
    assert_eq!(number(&state), Some(1), "undo restores the number assigned at add");
    run(&mut state, CommandKind::Redo);
    assert_eq!(number(&state), Some(31), "redo restores it");
    // A refused number (0 names no tool) changes nothing.
    run(
        &mut state,
        CommandKind::SetToolNumber {
            name: TOOL.to_owned(),
            number: Some(0),
        },
    );
    assert_eq!(number(&state), Some(31));
    assert!(
        state.status.contains("tool number not set"),
        "{}",
        state.status
    );
}

#[test]
fn the_editor_draft_shows_the_tools_own_number() {
    let mut state = with_tool();
    state.tool_ui.name = TOOL.to_owned();
    state.sync_tool_ui();
    assert_eq!(
        state.tool_ui.number, 1,
        "a freshly added tool starts with its assigned T number"
    );
    run(
        &mut state,
        CommandKind::SetToolNumber {
            name: TOOL.to_owned(),
            number: Some(31),
        },
    );
    state.sync_tool_ui();
    assert_eq!(
        state.tool_ui.number, 31,
        "the draft mirrors the tool's number"
    );
    // Clearing to None (#2442) is refused and leaves the tool's number intact.
    run(
        &mut state,
        CommandKind::SetToolNumber {
            name: TOOL.to_owned(),
            number: None,
        },
    );
    assert_eq!(number(&state), Some(31));
    assert!(
        state.status.contains("tool number not set"),
        "{}",
        state.status
    );
    state.sync_tool_ui();
    assert_eq!(state.tool_ui.number, 31);
}

/// #3667: a new tool's typed number is compared with the number `AddTool`
/// gives, which skips the machine's reserved pockets. With T1 reserved for
/// a probe, a typed 1 must queue `SetToolNumber` (which then refuses by
/// name), and a typed 2 is the number `AddTool` gives, so nothing is queued.
#[test]
fn a_new_tools_typed_number_is_compared_with_the_reserved_aware_allocation() {
    use camcraft_app::commands::{History, LoadMachine};
    let mut state = State::new();
    let machine = camcraft_app::machine::parse_mch(
        r#"{"tooling": {"reserved": [{"number": 1, "use": "probe"}]}}"#,
    )
    .expect("reservation machine");
    History::default().execute(
        &state.world,
        LoadMachine::new(&state.world, "reserved.mch".into(), Some(machine)).expect("mount"),
    );
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == TOOL)
        .map(|(_, t)| t)
        .expect("catalog tool");
    state.tool_ui = crate::state::ToolUi::from_tool(TOOL, &tool, false);
    let queued = |state: &State| {
        state.pending.iter().any(|k| {
            matches!(k, CommandKind::SetToolNumber { name, number: Some(1) } if name == TOOL)
        })
    };
    state.tool_ui.number = 1;
    state.pending.extend(super::tool_settings::number_if_changed(&state, TOOL));
    assert!(queued(&state), "T1 is reserved, so a typed 1 is not what AddTool gives");
    state.pending.clear();
    state.tool_ui.number = 2;
    state.pending.extend(super::tool_settings::number_if_changed(&state, TOOL));
    assert!(state.pending.is_empty(), "AddTool gives T2, so nothing is queued");
}
