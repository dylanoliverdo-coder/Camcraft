//! The group drawn for real (egui_kittest): the one list with its
//! summaries, the one-click way out of an open include, the hints.
//! Moved out of `boundary.rs` (400-line rule). Provenance: our own tests.
use super::*;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::{commands::ImportModel, model, tools::catalog};
use crate::egui_app::test_harness::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::state::{CommandKind, OpUi};

fn state_with_open_include() -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("tool");
    state.pending.push_back(CommandKind::AddTool { name: "EM-0400-2FL".into(), tool });
    let params = OpParams::Face { floor_stock: 0.0, holes: Default::default(),
        blend_turns: false, blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(25.0),
        cut_z: Height::fixed(10.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    state.pending.push_back(CommandKind::CreateOperation {
        name: "Face1".into(),
        tool: "EM-0400-2FL".into(),
        src: SrcRef::Stock,
        params,
    });
    state.drain_actions();
    let part = ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 10.0)));
    state.history.execute(&state.world, part);
    let op = model::find_by_name(&state.world, "Face1").and_then(|e| model::operation_of(&state.world, &e)).expect("op");
    state.op_ui = OpUi::from_op("Face1", &op);
    let f = model::find_by_name(&state.world, "part").and_then(|e| model::features_of(&state.world, &e)).expect("features");
    let i = f
        .edges
        .iter()
        .position(|t| {
            let (a, b) = (f.verts[t.a as usize], f.verts[t.b as usize]);
            a[2] == 10.0 && b[2] == 10.0 && a[1] == 20.0 && b[1] == 20.0
        })
        .expect("the north rim edge");
    let edge = camcraft_app::operation::run_pick(&state.world, "part", i as u32).expect("its run");
    state.op_ui.area.extra.push(ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Picks(vec![edge]) });
    state.op_ui.area.extra.push(ExtraBoundary { mode: BoundaryMode::Exclude, shape: BoundaryShape::Stock });
    state
}

#[test]
fn the_group_lists_each_boundary_with_its_shape_and_the_way_out() {
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::new(560.0, 1000.0))
        .build_ui_state(|ui, state: &mut State| boundary_group(ui, state), state_with_open_include());
    harness.run();
    assert!(harness.state().boundary_view.shown, "a set group opens");
    assert!(harness.query_by_label("1 edge, open chain").is_some());
    assert!(harness.query_by_label("stock outline, closed").is_some());
    assert!(harness.query_by_label("Extend to loop").is_some());
    assert!(harness.query_by_label("(i) roles, picking and the fill").is_some(), "the hints ride the (i) hover");
    assert!(harness.query_by_label_contains("Faces the stock top").is_some(), "the summary heads the group");
    harness.get_by_label("Use as open boundary").click();
    harness.run();
    let a = &harness.state().op_ui.area;
    assert_eq!(a.extra.len(), 1, "the open chain left the includes");
    assert!(a.open.is_some(), "and became the open boundary");
    assert!(harness.state().status.contains("Open - machine side A"), "{}", harness.state().status);
}

#[test]
fn each_boundary_role_combo_has_a_name() {
    // #1119: the role combo has no row label; it takes "Boundary N role".
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::new(560.0, 1000.0))
        .build_ui_state(|ui, state: &mut State| boundary_group(ui, state), state_with_open_include());
    harness.run();
    for name in ["Boundary 1 role", "Boundary 2 role"] {
        let combo = harness.get_by_label(name);
        assert_eq!(combo.accesskit_node().role(), egui::accesskit::Role::ComboBox, "{name}");
    }
}

#[test]
fn the_do_not_touch_clearance_is_named_by_its_label() {
    // #1119: the Clearance field takes the label beside it as its name.
    let mut harness = Harness::builder()
        .with_size(egui::Vec2::new(560.0, 1000.0))
        .build_ui_state(|ui, state: &mut State| boundary_group(ui, state), state_with_open_include());
    harness.run();
    let id = harness.get_by_role_and_label(egui::accesskit::Role::Label, "Clearance").accesskit_node().id();
    let named = harness
        .query_all_by_role(egui::accesskit::Role::SpinButton)
        .filter(|n| n.accesskit_node().labelled_by().any(|l| l.id() == id))
        .count();
    assert_eq!(named, 1, "one field is named by Clearance");
}
