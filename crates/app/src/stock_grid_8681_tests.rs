//! #8681 review: the body the program carries starts on the block the setup
//! takes over, including its floor, its shape and a setup that saved no copy.
//! Provenance: our own blocks.

use crate::commands::{ActivateSetup, CreateSetup, History, ImportModel, SetSetupStockSource, SetStock};
use crate::geometry::{cube, Point3};
use crate::schema::Location;
use crate::setup_stock::{self, StockSource};
use crate::stock::StockShape;
use crate::stock_sim::held::{self, FIELD_CARRY_SHAPE_REFUSAL};
use crate::stock_sim::{stock_grid, Backend, Body, CarriedStock, FIELD_BAND};

fn lowest(body: &Body) -> f64 {
    let n = body.dex.nx * body.dex.ny;
    (0..n).map(|k| body.floor_at(k)).filter(|z| z.is_finite()).fold(f64::INFINITY, f64::min)
}

fn column(world: &flecs_ecs::prelude::World) -> Body {
    match held::first_carried(world, Some("Setup2"), 2.0).expect("carried") {
        CarriedStock::Column(body) => body,
        CarriedStock::Field(_) => panic!("the column engine built a field"),
    }
}

fn field(world: &flecs_ecs::prelude::World) -> Result<Body, String> {
    held::with_engine(Backend::Field { band: FIELD_BAND }, || {
        match held::first_carried(world, Some("Setup2"), 2.0)? {
            CarriedStock::Field(f) => f.body(),
            CarriedStock::Column(_) => Err("the field engine built a column".into()),
        }
    })
}

/// Setup2 is a copy of Setup1 and takes that stock over. `then` changes Setup1.
fn carry(then: impl FnOnce(&flecs_ecs::prelude::World, &mut History)) -> flecs_ecs::prelude::World {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 16.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(10.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 90.0, dy: 70.0, dz: 20.0 }, at).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    if setup_stock::effective(&world, "Setup2") != Some(StockSource::FromPrevious) {
        h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("source"));
    }
    then(&world, &mut h);
    world
}

fn retake(world: &flecs_ecs::prelude::World, h: &mut History, shape: StockShape, at: Location) {
    h.execute(world, ActivateSetup::new(world, Some("Setup1")).expect("activate"));
    h.execute(world, SetStock::new(world, shape, at).expect("stock"));
}

/// Setup1's floor moved down 5 mm. The carried body stands on that floor.
#[test]
fn old_copy_8681_body_stands_on_the_source_floor() {
    let world = carry(|world, h| {
        let at = Location { pos: Point3::new(10.0, 0.0, -7.0), ..Default::default() };
        retake(world, h, StockShape::Box { dx: 90.0, dy: 70.0, dz: 25.0 }, at);
    });
    let floor = lowest(&column(&world));
    assert!((floor - -7.0).abs() < 1e-3, "column floor {floor}");
    let floor = lowest(&field(&world).expect("field"));
    assert!((floor - -7.0).abs() < 1e-3, "field floor {floor}");
}

/// Setup1 is now a bar. The field arm refuses it, and does not build the old box.
#[test]
fn old_copy_8681_field_refuses_a_cylinder_source() {
    let world = carry(|world, h| {
        let at = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
        retake(world, h, StockShape::Cylinder { diameter: 90.0, height: 25.0 }, at);
    });
    match field(&world) {
        Err(err) => assert!(err.contains(FIELD_CARRY_SHAPE_REFUSAL), "{err}"),
        Ok(_) => panic!("a bar was carried"),
    }
}

/// Setup1 is now a mesh whose bottom is Z 0. The carried body stands there.
#[test]
fn old_copy_8681_body_reads_the_source_mesh() {
    let world = carry(|world, h| {
        h.execute(world, ImportModel::from_mesh("low", cube(Point3::new(-30.0, -20.0, 0.0), Point3::new(30.0, 20.0, 16.0))));
        retake(world, h, StockShape::FromModel { source: "low".into() }, Location::default());
    });
    let floor = lowest(&column(&world));
    assert!(floor.abs() < 0.05, "column floor {floor}");
    let floor = lowest(&field(&world).expect("field"));
    assert!(floor.abs() < 0.05, "field floor {floor}");
}

/// Setup2 saved no stock of its own. The carry still starts on Setup1.
#[test]
fn old_copy_8681_setup_without_its_own_stock_carries_the_source() {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, 16.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(10.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 90.0, dy: 70.0, dz: 20.0 }, at).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), None).expect("empty Setup2"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup2", StockSource::FromPrevious).expect("source"));
    let solid = stock_grid(&world, Some("Setup2"), 2.0).expect("the source block");
    assert!((solid.stock_z - 18.0).abs() < 1e-3, "top {}", solid.stock_z);
    let floor = lowest(&column(&world));
    assert!((floor - -2.0).abs() < 1e-3, "column floor {floor}");
    let floor = lowest(&field(&world).expect("field"));
    assert!((floor - -2.0).abs() < 1e-3, "field floor {floor}");
}
