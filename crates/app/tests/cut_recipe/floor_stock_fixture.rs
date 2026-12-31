//! Synthetic stock and authored heights shared by both revision witnesses.

use std::path::PathBuf;

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use camcraft_app::machining2d::{Lead, PocketStrategy, Side};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

pub const TOOL: &str = "EM-0600-4FL";
pub const BASE_LIBRARY: &str = "b4-base-library.camrecipes";
pub const HEAD_LIBRARY: &str = "b4-head-library.camrecipes";
pub const CASES: [(OpType, &str, &str); 3] = [
    (OpType::Face, "Face", "b4-base-face.camproj"),
    (OpType::Pocket, "Pocket", "b4-base-pocket.camproj"),
    (OpType::Contour, "Contour", "b4-base-contour.camproj"),
];

/// Where the witnesses read and write their files, or `None` when no directory is set.
/// The release gate runs every ignored test with no directory, so each witness then returns early.
pub fn witness_dir() -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os("CAMCRAFT_4718_RECIPE_WITNESS_DIR")?);
    assert!(path.is_absolute(), "the witness directory must be absolute");
    Some(path)
}

/// Printed last by each witness: a pass without this line only returned early.
pub fn witness_done(test: &str) {
    println!("4718 witness done: {test}");
}

pub fn document() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("box stock"));
    let (_, tool) = catalog().into_iter().find(|(name, _)| *name == TOOL).expect("catalog tool");
    history.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    (world, history)
}

pub fn params(kind: OpType) -> OpParams {
    let mut params = operation::seed_params(kind.ordinal());
    let top = Height::fixed(10.0);
    let bottom = Height::fixed(4.0);
    let clearance = Height::fixed(15.0);
    match &mut params {
        OpParams::Face { clearance_z, cut_z, top_z, stepdown, stepover, .. } => {
            *clearance_z = clearance;
            *cut_z = bottom;
            *top_z = Some(top);
            *stepdown = Some(2.0);
            *stepover = 2.5;
        }
        OpParams::Pocket { clearance_z, top_z, bottom_z, retract_z, stepdown, stepover, strategy, entry, .. } => {
            *clearance_z = clearance;
            *top_z = top;
            *bottom_z = bottom;
            *retract_z = None;
            *stepdown = 2.0;
            *stepover = 2.5;
            *strategy = PocketStrategy::Zigzag;
            *entry = Entry3D::Plunge;
        }
        OpParams::Contour { clearance_z, retract_z, top_z, bottom_z, stepdown, side, lead, entry, .. } => {
            *clearance_z = clearance;
            *retract_z = Height::fixed(12.0);
            *top_z = top;
            *bottom_z = bottom;
            *stepdown = 2.0;
            *side = Side::Outside;
            *lead = Lead::None;
            *entry = Entry3D::Plunge;
        }
        _ => panic!("operation has no floor allowance"),
    }
    params
}

pub fn create(world: &World, history: &mut History, name: &str, params: OpParams) {
    let command = CreateOperation::new(world, name, TOOL, SrcRef::Stock, params)
        .unwrap_or_else(|error| panic!("create {name}: {error}"));
    history.execute(world, command);
}

pub fn generate(world: &World, history: &mut History, name: &str) -> Toolpath {
    let command = GenerateOperation::new(world, name).unwrap_or_else(|error| panic!("generate {name}: {error}"));
    history.execute(world, command);
    let entity = model::find_by_name(world, name).expect("operation");
    model::toolpath_of(world, &entity).expect("generated path").path
}

pub fn assert_cut(path: &Toolpath, name: &str, expected: f64) {
    let last_cut = path
        .moves
        .iter()
        .filter(|m| m.kind != MoveKind::Rapid)
        .map(|m| m.to.z)
        .fold(f64::INFINITY, f64::min);
    assert!((last_cut - expected).abs() < 1e-8, "{name}: expected last cut at {expected}, got {last_cut}");
}
