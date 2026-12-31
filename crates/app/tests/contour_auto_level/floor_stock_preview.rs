//! Gate map (#4718): covers camcraft_app::operation (stock Pocket preview).
//! Provenance: a synthetic box and an internal rectangular part.

use std::f64::consts::{FRAC_1_SQRT_2, SQRT_2};

use camcraft_app::commands::{AddTool, CreateOperation, History, ImportModel, SetStock};
use camcraft_app::geo2d::{Point2, Region};
use camcraft_app::geometry::{Mesh, Point3};
use camcraft_app::operation::{self, Height, HeightReference, OpParams, OpType, SrcRef, Tilt};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::{model, project, world::new_world};
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

use super::common::solid_part::{plate, rect};

fn stock_pocket(bottom: f64) -> World {
    let world = new_world();
    let mut history = History::default();
    let mut facets = Vec::new();
    // The island stands to (32 + 8) / sqrt(2) along the tool axis.
    plate(&rect(30.0, -3.0, 32.0, 3.0), None, 6.0, 8.0, &mut facets);
    history.execute(&world, ImportModel::from_mesh("part", Mesh::from_facets(facets)));
    let stock = StockShape::Box { dx: 40.0, dy: 30.0, dz: 10.0 };
    let at = Location { pos: Point3::new(20.0, 0.0, 0.0), ..Default::default() };
    history.execute(&world, SetStock::new(&world, stock, at).expect("stock"));
    let tool = catalog().into_iter().find(|(name, _)| *name == "EM-0600-4FL").expect("catalog tool").1;
    history.execute(&world, AddTool::new(&world, "Mill", tool).expect("tool"));
    let mut params = operation::seed_params(OpType::Pocket.ordinal());
    let OpParams::Pocket { top_z, bottom_z, clearance_z, tilt, .. } = &mut params else { panic!("pocket seed") };
    *top_z = Height::of(HeightReference::TopOfStock, -2.0);
    *bottom_z = Height::fixed(bottom);
    *clearance_z = Height::fixed(40.0);
    *tilt = Some(Tilt { basis_version: 1, a_deg: 0.0, b_deg: 45.0, origin: [0.0; 3] });
    let create = CreateOperation::new(&world, "Cut", "Mill", SrcRef::Stock, params).expect("stock Pocket");
    history.execute(&world, create);
    world
}

// Use the wire spelling so the zero control can run with the same test
// source on the base, where the Pocket's params have no floor stock field.
fn with_allowance(world: &World, allowance: f64) -> World {
    let saved = project::save_text(world).expect("save project");
    let mut document: Value = serde_json::from_str(&saved).expect("project JSON");
    let operation = document["entities"].as_array_mut().expect("entities")
        .iter_mut().find(|entity| entity["name"] == "Cut").expect("saved operation");
    let pocket = operation["operation"]["params"]["pocket"].as_object_mut().expect("saved Pocket params");
    pocket.insert("floor_stock".into(), json!(allowance));
    if allowance != 0.0 {
        document["version"] = json!(98);
    }
    let restored = new_world();
    project::open(&restored, &document.to_string()).expect("open project with allowance");
    restored
}

fn preview(world: &World) -> Region {
    let entity = model::find_by_name(world, "Cut").expect("operation");
    let op = model::operation_of(world, &entity).expect("stored operation");
    operation::region_of(world, &op).expect("cutting region")
}

fn assert_near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-3, "expected {expected}, got {actual}");
}

#[test]
fn zero_allowance_keeps_the_stock_pocket_preview() {
    let world = stock_pocket(27.0);
    let negative_zero = with_allowance(&world, -0.0);
    for world in [&world, &negative_zero] {
        let drawn = preview(world);
        let (min, max) = drawn.bounds().expect("preview bounds");
        let area = drawn.area();
        eprintln!("stock Pocket preview: x {}..{}, y {}..{}, area {area}", min.x, max.x, min.y, max.y);
        assert_eq!(drawn.loops().len(), 1);
        // The base sections at the folded Top of Stock - 2. The stock's
        // section has x = 40 - 2 sqrt(2) .. 40 before projection. Drawing
        // it at setup height 8 moves it along the axis by 5 sqrt(2) - 25 in X.
        assert_near(min.x, 15.0 + 3.0 * SQRT_2);
        assert_near(max.x, 15.0 + 5.0 * SQRT_2);
        assert_near(min.y, -15.0);
        assert_near(max.y, 15.0);
        assert_near(area, 60.0 * SQRT_2);
    }
}

#[test]
fn nonzero_allowance_shows_the_island_on_the_base_plane() {
    for (nominal, allowance) in [(30.0, -3.0), (27.0, -0.25)] {
        let world = with_allowance(&stock_pocket(nominal), allowance);
        let drawn = preview(&world);
        let (min, max) = drawn.bounds().expect("preview bounds");
        let offset = 8.0 * FRAC_1_SQRT_2;
        // Project the sampled stock silhouette at the base's plane 8.
        // Sixteen midpoint sections span x + z = 0 to 50. The two
        // outline extrema are at x + z = 10 and 40. The nearest
        // sections are at 10.9375 and 39.0625, so each edge moves in
        // by half of 0.9375 mm after the 45-degree projection.
        let inset = 0.46875;
        assert_eq!(drawn.loops().len(), 2);
        assert_near(min.x, offset - 5.0 + inset);
        assert_near(max.x, offset + 20.0 - inset);
        assert!(drawn.contains(Point2::new(5.0, 0.0)), "clear stock");
        assert!(!drawn.contains(Point2::new(offset + 11.75, 0.0)), "kept island");
    }
}
