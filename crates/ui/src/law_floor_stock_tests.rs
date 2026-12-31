//! Height-plane display test for floor stock (#4718, split from `law_tests.rs`).

use camcraft_app::commands::{AddTool, CreateOperation, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::interact::height_planes;
use crate::state::{CommandKind, State};

fn contour(clearance_z: Height) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z,
        retract_z: Height::fixed(15.0),
        top_z: Height::fixed(10.0),
        bottom_z: Height::fixed(2.0),
        stepdown: 2.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: camcraft_app::links::Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

fn state_with(name: &str, params: OpParams) -> State {
    let mut state = State::new();
    state.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 40.0, dy: 40.0, dz: 20.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    state.drain_actions();
    let em = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0400-2FL")
        .map(|(_, t)| t)
        .expect("catalog entry");
    state
        .history
        .execute(&state.world, AddTool::new(&state.world, "EM-0400-2FL", em).expect("tool"));
    state.history.execute(
        &state.world,
        ImportModel::from_mesh("part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0))),
    );
    state.history.execute(
        &state.world,
        CreateOperation::new(&state.world, name, "EM-0400-2FL", SrcRef::Stock, params.clone())
            .expect("operation"),
    );
    state.op_ui.name = name.into();
    state.op_ui.tool = "EM-0400-2FL".into();
    state.op_ui.params = params;
    state.pending.push_back(CommandKind::Select(Some(name.into())));
    state.drain_actions();
    state
}

#[test]
fn floor_stock_is_explained_on_the_effective_bottom_plane() {
    let mut params = contour(Height::fixed(25.0));
    let OpParams::Contour { bottom_z, floor_stock, .. } = &mut params else {
        panic!("contour");
    };
    *bottom_z = Height::of(HeightReference::TopOfStock, -15.0);
    *floor_stock = 1.0;
    let state = state_with("C1", params);
    let cut = height_planes(&state).into_iter().find(|p| p.name == "Bottom").expect("bottom plane");
    assert_eq!(cut.z, 6.0);
    let rows = crate::egui_app::heights_key::rows(&state);
    let row = rows.iter().find(|row| row.name == "Bottom").expect("bottom row");
    assert!(row.value.contains("Z +6.000 mm") && row.value.contains("Floor stock +1.00"), "{}", row.value);
}
