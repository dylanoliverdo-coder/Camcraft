//! #6534: a whole-model outside 2D Contour of the public plate (about 117k facets, 15k distinct
//! vertex heights from its modelled threads) used to spin for over half an hour in the depth
//! ladder. It now generates; the plane-read bound itself is pinned in camcraft-motion
//! (`contour_depth_budget_tests`). The wall-clock limit here is a loose backstop only.
//!
//! Gate map: covers app::commands (GenerateOperation) over camcraft_motion::machining2d::contour_whole.
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::links::Links;
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, HeightReference, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOOL: &str = "EM-1200-2FL";

#[test]
fn plate_outside_contour_whole_model_generates() {
    let world = new_world();
    let mut h = History::default();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    let imp = ImportModel::new(&path).expect("plate imports");
    let name = imp.name.clone();
    h.execute(&world, imp);
    let loc = Location { pos: Point3::new(22.0, 89.5, -1.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 48.0, dy: 183.0, dz: 17.0 }, loc).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let p = OpParams::Contour {
        stock_to_leave: 0.0,
        floor_stock: 0.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 20.5),
        retract_z: Height::of(HeightReference::TopOfStock, 13.5),
        top_z: Height::of(HeightReference::TopOfModel, 0.0),
        bottom_z: Height::of(HeightReference::BottomOfModel, -0.5),
        stepdown: 4.0,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        side: Side::Outside,
        lead: Lead::Linear { length: 8.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::default(),
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        picks: Default::default(),
        finish: None,
        finish_feed: None,
    };
    h.execute(&world, CreateOperation::new(&world, "Op1", TOOL, SrcRef::Entity(name), p).expect("create"));
    let t = std::time::Instant::now();
    let g = GenerateOperation::new(&world, "Op1").expect("the whole-model outside contour of the plate generates");
    h.execute(&world, g);
    eprintln!("plate generate: {:?}", t.elapsed());
    let e = camcraft_app::model::find_by_name(&world, "Op1").expect("op");
    let path = &camcraft_app::model::toolpath_of(&world, &e).expect("a cached path: a named refusal fails here").path;
    assert!(path.moves.iter().any(|m| m.kind == camcraft_app::cl::MoveKind::Feed), "the contour cuts");
    assert!(t.elapsed().as_secs() < 120, "generate took {:?}", t.elapsed());
}
