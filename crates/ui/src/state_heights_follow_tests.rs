//! The status line says that a fixed height keeps its place in the part when
//! the work zero moves. Provenance: our own tests; no vendor material.
//! Gate map: covers ui::state_heights_follow.

use camcraft_app::commands::{AddTool, CreateOperation, SetStock};
use camcraft_app::operation::{Height, HeightReference, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0600-4FL";

/// A pocket with `fixed` of its heights typed as values.
fn pocketed(fixed: bool) -> State {
    let mut state = State::new();
    fill(&mut state, fixed);
    state
}

/// The tool, the stock, the pocket and the zero 60, in the open document.
fn fill(state: &mut State, fixed: bool) {
    let world = &state.world;
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    state.history.execute(world, AddTool::new(world, TOOL, tool).expect("tool"));
    let shape = StockShape::Box { dx: 60.0, dy: 60.0, dz: 60.0 };
    state.history.execute(world, SetStock::new(world, shape, Location::default()).expect("stock"));
    let mut params = seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { top_z, bottom_z, .. } = &mut params {
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = if fixed { Height::fixed(20.0) } else { Height::of(HeightReference::TopOfStock, -40.0) };
    }
    state.history.execute(world, CreateOperation::new(world, "Pocket1", TOOL, SrcRef::Stock, params).expect("pocket"));
    state.doc_version += 1;
    zero(state, 60.0);
}

fn run(state: &mut State, command: CommandKind) {
    state.pending.push_back(command);
    state.drain_actions();
}

fn zero(state: &mut State, z: f64) {
    run(state, CommandKind::SetWcs { pos: [0.0, 0.0, z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
}

#[test]
fn a_moved_zero_says_which_number_changed() {
    let mut state = pocketed(true);
    zero(&mut state, 80.0);
    let want = "1 fixed height keeps its place in the part: Z -40.000 is now Z -60.000";
    assert!(state.status.ends_with(want), "{}", *state.status);
    // Undo moves the zero back: the number changes again, and it is said.
    run(&mut state, CommandKind::Undo);
    assert!(state.status.ends_with("Z -60.000 is now Z -40.000"), "{}", *state.status);
}

#[test]
fn nothing_is_said_without_a_change_of_a_typed_number() {
    let mut state = pocketed(false);
    zero(&mut state, 80.0);
    assert!(!state.status.contains("in the part"), "no fixed height: {}", *state.status);
    let mut state = pocketed(true);
    run(&mut state, CommandKind::SetWcs { pos: [5.0, 0.0, 60.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    assert!(!state.status.contains("in the part"), "X moved, Z did not: {}", *state.status);
    // Another document is no moved zero.
    zero(&mut state, 80.0);
    state.history.mark_clean();
    run(&mut state, CommandKind::NewDocument);
    assert!(!state.status.contains("in the part"), "{}", *state.status);
}

/// The clearance and the retract of a rotary flow are radii about the rotation
/// axis: a moved work zero changes no number of them.
#[test]
fn the_radii_of_a_rotary_operation_are_no_planes() {
    for kind in [OpType::RotaryFlow, OpType::RotaryGuided] {
        let mut state = pocketed(true);
        let e = camcraft_app::model::find_by_name(&state.world, "Pocket1").expect("the operation");
        let mut op = camcraft_app::model::operation_of(&state.world, &e).expect("an operation");
        op.params = seed_params(kind.ordinal());
        if let OpParams::RotaryFlow { clearance_z, .. } | OpParams::RotaryGuided { clearance_z, .. } = &mut op.params {
            *clearance_z = Height::fixed(45.0);
        }
        e.entity_view(&state.world).set(op);
        zero(&mut state, 80.0);
        assert!(!state.status.contains("in the part"), "{kind:?}: {}", *state.status);
    }
}

/// Another document has its own zeros: switching to it says nothing of a move.
#[test]
fn another_document_with_another_zero_says_nothing() {
    let mut state = pocketed(true);
    let first = state.document_id();
    run(&mut state, CommandKind::NewDocument);
    fill(&mut state, true);
    zero(&mut state, 80.0);
    assert!(state.status.contains("in the part"), "a move inside the second document is said: {}", *state.status);
    *state.status = String::new();
    assert!(state.activate_document(first));
    run(&mut state, CommandKind::Select(None));
    assert!(!state.status.contains("in the part"), "{}", *state.status);
}

/// The heights of a tilted operation do not count from the work zero: moving
/// the zero says nothing of them, also where the zero lands on the tilt's origin.
#[test]
fn a_moved_zero_says_nothing_of_a_tilted_operation() {
    use camcraft_app::operation::Tilt;
    for origin_z in [0.0, 7.0] {
        let mut state = pocketed(true);
        let entity = camcraft_app::model::find_by_name(&state.world, "Pocket1").expect("Pocket1");
        let mut params = camcraft_app::model::operation_of(&state.world, &entity).expect("operation").params;
        if let OpParams::Pocket { tilt, .. } = &mut params {
            *tilt = Some(Tilt { a_deg: 30.0, b_deg: 0.0, origin: [0.0, 0.0, origin_z], basis_version: 1 });
        }
        run(&mut state, CommandKind::EditOperationParams { name: "Pocket1".into(), params });
        zero(&mut state, origin_z);
        assert!(!state.status.contains("in the part"), "origin {origin_z}: {}", *state.status);
    }
}
