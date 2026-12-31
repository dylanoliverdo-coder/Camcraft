//! #1929: structural assertion that the Trace and Engrave operation pages
//! state that the tool centre follows the outline itself.
//! Gate map (#1929): covers ui::boundary_summary, ui::egui_app::boundary,
//! ui::egui_app::op_page.
//! Provenance: our own structural UI test over egui_kittest and AccessKit.

use camcraft_app::operation::OpType;
use camcraft_app::stock::StockShape;

use super::*;

fn open_ride_page(name: &str, kind: OpType) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder()
        .with_size(Vec2::new(1280.0, 1000.0))
        .build_ui_state(frame, ShellUi::blank());
    let state = &mut h.state_mut().state;
    rack(state, &["EM-0600-4FL"]);
    let params = crate::operations::quick_params(kind.ordinal());
    state.pending.extend([
        CommandKind::SetStock {
            shape: StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 },
            pos: [0.0; 3],
            yaw_deg: 0.0,
        },
        CommandKind::CreateOperation {
            name: name.into(),
            tool: "EM-0600-4FL".into(),
            src: SrcRef::Stock,
            params,
        },
    ]);
    state.drain_actions();
    crate::actions::target(state, UiTarget::Operation(name.into()));
    h.run_steps(2);
    // Flow slice 18b: the page opens Geometry on first show; a click would fold it.
    if h.query_by_label("Boundary").is_none() {
        h.get_by_label("Geometry").click();
        h.run_steps(2);
    }
    h
}

#[test]
fn trace_and_engrave_pages_state_that_the_tool_centre_rides_the_outline() {
    for (name, kind, label) in [
        ("Trace1", OpType::Trace, "Trace"),
        ("Engrave1", OpType::Engrave, "Engrave"),
    ] {
        let mut h = open_ride_page(name, kind);
        let boundary = h.get_by_label("Boundary");
        boundary.scroll_to_me();
        h.run();
        h.get_by_label("Boundary").click();
        h.run_steps(2);
        assert!(h.state().state.boundary_view.shown, "{label}: Boundary group opened");
        let want = format!("Tool as {label} cuts: its centre rides the outline itself");
        assert!(
            h.query_by_label_contains(&want).is_some(),
            "{label}: expected AccessKit label containing {want:?}"
        );
        let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
        assert!(
            texts.iter().any(|t| t.contains("its centre rides the outline itself")),
            "{label}: expected painted centreline note; painted: {texts:?}"
        );
    }
}
