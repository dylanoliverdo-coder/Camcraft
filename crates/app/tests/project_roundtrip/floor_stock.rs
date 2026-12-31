//! Conditional project-file version (v98) and round-trip tests for #4718 floor stock.

use camcraft_app::commands::{AddTool, CreateOperation, History, SetStock};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;

fn catalog_tool(name: &str) -> Tool {
    catalog()
        .into_iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t)
        .expect("catalog tool")
}

#[test]
fn floor_stock_project_version_is_conditional_and_round_trips() {
    const TOOL: &str = "EM-0400-2FL";
    assert_eq!(project::FLOOR_STOCK_PROJECT_VERSION, 98);
    for kind in [OpType::Face, OpType::Contour, OpType::Pocket] {
        for allowance in [0.0, -0.0, 0.5, -0.5] {
            let world = new_world();
            let mut history = History::default();
            let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 };
            history.execute(
                &world,
                SetStock::new(&world, stock, Location::default()).expect("stock"),
            );
            history.execute(&world, AddTool::new(&world, TOOL, catalog_tool(TOOL)).expect("tool"));
            let mut params = operation::seed_params(kind.ordinal());
            match &mut params {
                OpParams::Face { floor_stock, cut_z, top_z, stepdown, .. } => {
                    *floor_stock = allowance;
                    *cut_z = Height::fixed(5.0);
                    *top_z = Some(Height::fixed(10.0));
                    *stepdown = Some(2.0);
                }
                OpParams::Contour { floor_stock, bottom_z, top_z, .. }
                | OpParams::Pocket { floor_stock, bottom_z, top_z, .. } => {
                    *floor_stock = allowance;
                    *bottom_z = Height::fixed(5.0);
                    *top_z = Height::fixed(10.0);
                }
                _ => panic!("unexpected operation kind {kind:?}"),
            }
            history.execute(
                &world,
                CreateOperation::new(&world, "Cut", TOOL, SrcRef::Stock, params).expect("operation"),
            );
            let version = if allowance == 0.0 {
                project::PROJECT_VERSION
            } else {
                project::FLOOR_STOCK_PROJECT_VERSION
            };
            let text = project::save_text(&world).expect("save");
            let doc: serde_json::Value = serde_json::from_str(&text).expect("saved JSON");
            assert_eq!(doc["version"].as_u64(), Some(u64::from(version)));
            assert_eq!(text.contains("\"floor_stock\""), allowance != 0.0);

            let reopened = new_world();
            project::open(&reopened, &text).expect("open saved operation");
            let entity = model::find_by_name(&reopened, "Cut").expect("loaded entity");
            let loaded = model::operation_of(&reopened, &entity).expect("loaded operation");
            assert_eq!(loaded.params.floor_stock(), Some(allowance));
            assert_eq!(project::collect(&reopened).version, version);
        }
    }
}
