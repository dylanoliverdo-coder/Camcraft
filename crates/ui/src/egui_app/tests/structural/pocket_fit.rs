//! #3859: the operation page shows the existing 2D Pocket fit warning.
//! Gate map: covers ui::egui_app::op_page and ui::pocket_fit_memo.
//! Provenance: our own MCP pocket-fit fixture and the shipping shell.

use camcraft_app::operation::{self, AreaControls, Containment, OpType};
use camcraft_app::stock::StockShape;

use super::*;
use crate::height_memo::pocket_fit::builds;

const POCKET: &str = "P1";
const TOOL: &str = "EM-1000-4FL";
const WARNING: &str = concat!(
    "P1: the tool 'EM-1000-4FL' is 10.000 mm wide and has no position inside the pocket; ",
    "Generate will refuse it as narrower than the tool - choose a smaller tool or less stock to leave",
);

fn stock_box(width: f64) -> CommandKind {
    CommandKind::SetStock {
        shape: StockShape::Box {
            dx: width,
            dy: width,
            dz: 10.0,
        },
        pos: [0.0; 3],
        yaw_deg: 0.0,
    }
}

fn pocket_page() -> (Harness<'static, ShellUi>, OpParams) {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 1000.0))
        .build_ui_state(frame, ShellUi::blank());
    let state = &mut h.state_mut().state;
    rack(state, &[TOOL]);
    let mut params = crate::operations::quick_params(OpType::Pocket.ordinal());
    let OpParams::Pocket {
        top_z,
        bottom_z,
        stock_to_leave,
        ..
    } = &mut params
    else {
        panic!("2D Pocket parameters");
    };
    *top_z = Height::fixed(10.0);
    *bottom_z = Height::fixed(6.0);
    *stock_to_leave = 0.0;
    state.pending.extend([
        stock_box(8.0),
        CommandKind::CreateOperation {
            name: POCKET.into(),
            tool: TOOL.into(),
            src: SrcRef::Stock,
            params: params.clone(),
        },
    ]);
    state.drain_actions();
    crate::actions::target(state, UiTarget::Operation(POCKET.into()));
    h.run_steps(2);
    // Flow slice 14: Geometry is open on first show of the group page.
    h.run_steps(2);
    (h, params)
}

fn boundary(params: &OpParams, containment: Containment) -> CommandKind {
    CommandKind::EditOperationBoundary {
        name: POCKET.into(),
        params: params.clone(),
        area: AreaControls {
            containment: Some(containment),
            ..AreaControls::default()
        },
    }
}

fn painted_warning(h: &Harness<'static, ShellUi>) -> Option<String> {
    painted(h)
        .into_iter()
        .map(|(text, _)| text)
        .find(|text| text.contains("has no position inside the pocket"))
}

#[test]
fn pocket_fit_warning_follows_containment_on_the_operation_page() {
    let (mut h, params) = pocket_page();

    for (containment, expected) in [
        (Containment::Outside, None),
        (Containment::Inside, Some(WARNING)),
    ] {
        h.state_mut()
            .state
            .pending
            .push_back(boundary(&params, containment));
        h.run_steps(2);
        let advice = operation::pocket_fit_advice(&h.state().state.world, POCKET);
        assert_eq!(
            advice.as_deref(),
            expected,
            "existing advice for the test fixture"
        );
        assert_eq!(
            painted_warning(&h).as_deref(),
            expected,
            "warning on the Geometry tab for {containment:?}"
        );
    }
}

#[test]
fn pocket_fit_advice_rebuilds_once_per_changed_input() {
    let (mut h, mut params) = pocket_page();
    assert_eq!(painted_warning(&h).as_deref(), Some(WARNING));
    let before = builds();
    h.run_steps(3);
    assert_eq!(builds(), before, "still frames keep the warning");

    let check = |h: &mut Harness<'static, ShellUi>, command, changed| {
        let before = builds();
        h.state_mut().state.pending.push_back(command);
        h.run_steps(3);
        assert_eq!(builds(), before + 1, "rebuild once after {changed}");
    };
    check(
        &mut h,
        boundary(&params, Containment::Outside),
        "containment changes to Outside",
    );
    assert_eq!(painted_warning(&h), None);
    let before = builds();
    h.run_steps(3);
    assert_eq!(builds(), before, "still frames keep the absent warning");

    check(
        &mut h,
        boundary(&params, Containment::Inside),
        "containment changes to Inside",
    );
    assert_eq!(painted_warning(&h).as_deref(), Some(WARNING));
    check(&mut h, stock_box(12.0), "the stock gets wider");
    assert_eq!(painted_warning(&h), None);

    let OpParams::Pocket { stock_to_leave, .. } = &mut params else {
        panic!("2D Pocket parameters");
    };
    *stock_to_leave = 1.5;
    check(
        &mut h,
        CommandKind::EditOperationParams {
            name: POCKET.into(),
            params,
        },
        "stock to leave changes",
    );
    assert!(painted_warning(&h).is_some_and(|text| text.contains("1.500 mm left on each wall")));

    let (_, tool) = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(name, _)| *name == "EM-0400-2FL")
        .expect("4 mm tool");
    check(
        &mut h,
        CommandKind::ChangeTool {
            name: TOOL.into(),
            tool,
        },
        "the same tool record gets a smaller diameter",
    );
    assert_eq!(painted_warning(&h), None);
}
