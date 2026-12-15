//! #5172: after Apply suggestion on a turning operation that states its
//! own spindle speed, the Feeds group's Apply suggestion is off. The
//! shared tool's Vc stays different, and that difference is not a reason
//! to offer the button again.
//! Provenance: our own page law; no vendor material consulted.

use egui::Vec2;
use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::commands::{AddTool, ApplyCuttingData, ChangeTool, CreateOperation, SetWorkMaterial};
use camcraft_app::model;
use camcraft_app::operation::{KindInfo, OpType, SrcRef};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{catalog, TurningData, WorkMaterial};

use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, OpUi, State, UiTarget};

const INSERT: &str = "TN-1600-0R8";

fn operation(state: &State) -> Operation {
    model::find_by_name(&state.world, "Op").and_then(|e| model::operation_of(&state.world, &e)).expect("Op")
}

fn tool(state: &State) -> camcraft_app::tools::Tool {
    model::find_by_name(&state.world, INSERT).and_then(|e| model::tool_of(&state.world, &e)).expect("insert")
}

/// The same feed the Feeds group compares to the suggestion.
fn feed_of(op: &Operation) -> f64 {
    camcraft_app::cutting::feed_of(&op.params)
        .or_else(|| {
            let mut q = op.params.clone();
            camcraft_app::cutting_turn::turn_feeds_mut(&mut q).map(|(f, _)| *f)
        })
        .unwrap_or(0.0)
}

fn mirror(state: &mut State) {
    let op = operation(state);
    state.op_ui = OpUi::from_op("Op", &op);
    state.ui_target = UiTarget::Operation("Op".into());
}

/// A lathe, bar stock, a turning insert and one Facing that states its
/// own spindle speed. The tool's turning data is away from the suggestion.
fn prepared() -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::LoadBuiltinMachine("Lathe".to_string()));
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Cylinder { diameter: 34.0, height: 84.0 },
        pos: [0.0, 0.0, -84.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    let insert = catalog().into_iter().find(|(n, _)| *n == INSERT).map(|(_, t)| t).expect("catalog insert");
    state.history.execute(&state.world, AddTool::new(&state.world, INSERT, insert).expect("tool"));
    let kind = KindInfo::ALL.iter().position(|k| k.ty == OpType::Facing).expect("Facing");
    let params = crate::operations::retype(&super::super::dialog_tests::face(), kind);
    state.history.execute(
        &state.world,
        CreateOperation::with_spindle_rpm(&state.world, "Op", INSERT, SrcRef::Stock, params, Some(1500.0), false).expect("operation"),
    );
    state.history.execute(
        &state.world,
        SetWorkMaterial::new(&state.world, Some(WorkMaterial::MildSteel)).expect("material"),
    );
    let mut stated = tool(&state);
    stated.turning = Some(TurningData { vc: 90.0, feed_per_rev: 0.07, max_rpm: Some(2500.0) });
    state.history.execute(&state.world, ChangeTool::new(&state.world, INSERT, stated).expect("state the tool"));
    state
}

fn show(state: State) -> Harness<'static, State> {
    let mut harness = Harness::builder()
        .with_size(Vec2::new(620.0, 900.0))
        .build_ui_state(|ui, st: &mut State| super::cutting_group(ui, st, "Op"), state);
    harness.run();
    harness
}

#[test]
fn apply_suggestion_is_off_when_an_overridden_turning_op_already_matches() {
    let mut state = prepared();
    let s = camcraft_app::cutting::suggest(&state.world, "Op").expect("a suggestion");
    assert!(s.turning.is_some(), "a Facing on the lathe is a turning suggestion");
    let stated = tool(&state).turning.expect("the tool states turning data");
    assert!(
        (stated.vc - s.vc).abs() > 1.0 || (stated.feed_per_rev - s.fz).abs() > 1e-3,
        "the tool's turning data must differ from the suggestion, else this test proves nothing: vc {} fz {}",
        s.vc,
        s.fz
    );
    let op = operation(&state);
    let rpm_now = op.spindle_rpm.expect("the override");
    assert!(
        (rpm_now - s.rpm).abs() >= 1e-9 || (feed_of(&op) - s.feed).abs() >= 1e-9,
        "before Apply the operation must differ from the suggestion"
    );
    mirror(&mut state);
    let mut harness = show(state);
    assert!(
        !harness.get_by_label("Apply suggestion").accesskit_node().is_disabled(),
        "a real difference keeps Apply suggestion enabled"
    );

    let before = tool(harness.state());
    {
        let st = harness.state_mut();
        let apply = ApplyCuttingData::new(&st.world, "Op").expect("apply");
        st.history.execute(&st.world, apply);
        mirror(st);
    }
    assert_eq!(tool(harness.state()), before, "an overridden operation writes nothing to the shared tool");
    harness.run();

    let st = harness.state();
    let op = operation(st);
    let s = camcraft_app::cutting::suggest(&st.world, "Op").expect("suggestion after apply");
    assert!(op.spindle_rpm.is_some_and(|r| (r - s.rpm).abs() < 1e-9), "the override is the suggested rpm");
    assert!((feed_of(&op) - s.feed).abs() < 1e-9, "the feed is the suggested feed");
    assert_eq!(op.params, st.op_ui.params, "the draft matches, so the button is not off for a dirty page");
    assert_eq!(op.area, st.op_ui.area, "the boundary draft matches too");
    let button = harness.get_by_label("Apply suggestion");
    assert!(
        button.accesskit_node().is_disabled(),
        "Apply suggestion stays offered while the operation already runs it: {:?}",
        button.accesskit_node().description()
    );
}
