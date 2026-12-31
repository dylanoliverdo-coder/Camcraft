//! The page and the pick apart: the fallback of `State::pane_target`. These tests set the
//! page alone, which only the crate's own tests can do.
//! Provenance: our own tests, moved from `crates/ui/tests/operations.rs`.

use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::STOCK_NAME;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};

use crate::state::{CommandKind, State, UiTarget};

fn catalog_tool(name: &str) -> Tool {
    catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t)
        .expect("catalog tool")
}

fn face_params() -> OpParams {
    OpParams::Face { floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(19.5),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    }
}

fn box_stock(dz: f64) -> CommandKind {
    CommandKind::SetStock {
        shape: StockShape::Box {
            dx: 60.0,
            dy: 60.0,
            dz,
        },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    }
}

/// 60x60x20 box stock at the origin and a catalog end mill, ready for a
/// face operation.
fn stock_and_tool(state: &mut State) {
    state.pending.push_back(box_stock(20.0));
    state.pending.push_back(CommandKind::AddTool {
        name: "EM-0400-2FL".into(),
        tool: catalog_tool("EM-0400-2FL"),
    });
    state.drain_actions();
    assert!(state.status.contains("tool EM-0400-2FL added"), "{:?}", state.status);
}

fn create_face(state: &mut State) {
    state.pending.push_back(CommandKind::CreateOperation {
        name: "Face1".into(),
        tool: "EM-0400-2FL".into(),
        src: SrcRef::Stock,
        params: face_params(),
    });
    state.drain_actions();
    assert_eq!(state.status, "operation Face1 created");
}

#[test]
fn pane_target_routes_then_falls_back_to_selection() {
    let mut state = State::new();
    stock_and_tool(&mut state);
    create_face(&mut state);

    // Selection alone routes the pane (the fallback).
    state.pending.push_back(CommandKind::Select(Some("Face1".into())));
    state.drain_actions();
    assert_eq!(state.pane_target(), UiTarget::Operation("Face1".into()));

    // An explicit target wins over the selection...
    state.ui_target = UiTarget::Tool("EM-0400-2FL".into());
    assert_eq!(state.pane_target(), UiTarget::Tool("EM-0400-2FL".into()));

    // ...and a target whose entity disappears stops holding the pane by
    // itself: the fallback (the selected operation) takes over.
    state.pending.push_back(CommandKind::DeleteTool("EM-0400-2FL".into()));
    state.drain_actions();
    assert_eq!(state.pane_target(), UiTarget::Operation("Face1".into()));

    // The stock page is a target even with no stock yet: creating it is
    // what that page is for.
    state.pending.push_back(CommandKind::DeleteByName(STOCK_NAME.into()));
    state.drain_actions();
    state.ui_target = UiTarget::Stock;
    assert_eq!(state.pane_target(), UiTarget::Stock);
}

#[test]
fn the_empty_tool_target_is_a_destination_not_a_ghost() {
    // CAM > Tool Library (and the Tools group) point at the tool page
    // without naming a tool - like Stock, the page doubles as the catalog
    // / new-draft form, so an empty name must resolve. A *named* tool that
    // no longer exists must not: the pane falls back instead of editing a
    // ghost.
    let mut state = State::new();
    stock_and_tool(&mut state);
    create_face(&mut state);
    state.pending.push_back(CommandKind::Select(Some("Face1".into())));
    state.drain_actions();

    state.ui_target = UiTarget::Tool(String::new());
    assert_eq!(state.pane_target(), UiTarget::Tool(String::new()));

    state.ui_target = UiTarget::Tool("ghost".into());
    assert_eq!(state.pane_target(), UiTarget::Operation("Face1".into()));
}

#[test]
fn the_page_falls_from_target_and_selection_to_the_empty_state() {
    let mut state = State::new();
    stock_and_tool(&mut state);
    create_face(&mut state);
    state.pending.push_back(CommandKind::Select(Some("Face1".into())));
    state.drain_actions();
    state.sync_ops_ui();
    assert_eq!(state.op_ui.name, "Face1");
    assert!(
        matches!(&state.pane_target(), UiTarget::Operation(n) if n == "Face1"),
        "selection resolves the page: {:?}",
        state.pane_target()
    );
    // An explicit target wins over the selection...
    state.ui_target = UiTarget::Operation("Face1".into());
    state.pending.push_back(CommandKind::Select(None));
    state.drain_actions();
    assert!(
        matches!(&state.pane_target(), UiTarget::Operation(n) if n == "Face1"),
        "the target still resolves: {:?}",
        state.pane_target()
    );
    // ...and with target and selection both gone (M9.1) the page falls to
    // its empty state - no ghost form re-prices itself, no name prefills.
    state.ui_target = UiTarget::None;
    state.sync_ops_ui();
    assert_eq!(state.pane_target(), UiTarget::None);
    assert_eq!(state.op_ui.name, "Face1", "the draft keeps its last mirror");
}
