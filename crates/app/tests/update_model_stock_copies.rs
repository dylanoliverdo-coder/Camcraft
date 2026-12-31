//! #7475: an update of a model, and its undo, keep the stock of each setup.
//! Two setups hold `FromModel` copies of two different models that had the
//! same name (a delete and a new import between them). The undo of an update
//! of that name gives each setup back its own stock, not the stock of the
//! first copy; the redo gives both the new mesh again.
//!
//! Gate map (#7475): covers app::commands::update_model (stock copies,
//! stock_restore).
//!
//! Provenance: our own pins over our own command law (M3.1 B); no vendor
//! material.

use camcraft_app::commands::{
    ActivateSetup, CreateSetup, DeleteEntity, History, ImportModel, SetStock, UpdateModel,
};
use camcraft_app::geometry::{Mesh, Point3, cube};
use camcraft_app::model;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

/// The solid block of the issue: 52 x 24 x 5 mm.
fn block() -> Mesh {
    cube(Point3::new(-26.0, -12.0, 0.0), Point3::new(26.0, 12.0, 5.0))
}

/// A second model of the same name, of a different size.
fn plate() -> Mesh {
    cube(Point3::new(-15.0, -10.0, 0.0), Point3::new(15.0, 10.0, 5.0))
}

/// The update's new mesh, different from both.
fn update() -> Mesh {
    cube(Point3::new(-40.0, -10.0, 0.0), Point3::new(40.0, 10.0, 5.0))
}

/// The largest X of the facets of the named entity: 26 for the block,
/// 15 for the plate, 40 for the update.
fn max_x(world: &World, name: &str) -> f64 {
    let e = model::find_by_name(world, name).expect("entity");
    let tris = model::facets_of(world, &e).expect("facets");
    tris.iter()
        .flat_map(|t| [t.a.x, t.b.x, t.c.x])
        .fold(f64::NEG_INFINITY, f64::max)
}

fn rev(world: &World, name: &str) -> u64 {
    let e = model::find_by_name(world, name).expect("entity");
    model::rev_of(world, &e)
}

fn from_p(world: &World) -> SetStock {
    SetStock::new(world, StockShape::FromModel { source: "P".into() }, Default::default())
        .expect("stock from P")
}

#[test]
fn update_undo_gives_each_setup_its_own_stock_back() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("P", block()));
    h.execute(&world, from_p(&world));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("materialize Setup1"));
    h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("clone into Setup2"));
    let a = camcraft_app::setup::stock_entity_name(&world, Some("Setup1"));
    let b = camcraft_app::setup::stock_entity_name(&world, Some("Setup2"));
    assert_ne!(a, b, "each setup has its own stock entity");

    // A new model with the same name gives Setup2 a different stock.
    h.execute(&world, DeleteEntity::new(&world, "P").expect("delete P"));
    h.execute(&world, ImportModel::from_mesh("P", plate()));
    h.execute(&world, ActivateSetup::new(&world, Some("Setup2")).expect("activate Setup2"));
    h.execute(&world, from_p(&world));
    assert_eq!(max_x(&world, &a), 26.0, "Setup1 holds the block");
    assert_eq!(max_x(&world, &b), 15.0, "Setup2 holds the plate");
    let (rev_a, rev_b) = (rev(&world, &a), rev(&world, &b));

    h.execute(&world, UpdateModel::new(&world, "P", update()).expect("update P"));
    assert_eq!(max_x(&world, &a), 40.0, "the update reaches each copy");
    assert_eq!(max_x(&world, &b), 40.0, "the update reaches each copy");

    assert!(h.undo(&world), "undo the update");
    assert_eq!(max_x(&world, &a), 26.0, "Setup1 gets its block back, not the plate");
    assert_eq!(max_x(&world, &b), 15.0, "Setup2 gets its plate back");
    assert_eq!(rev(&world, &a), rev_a, "Setup1's stock revision is back");
    assert_eq!(rev(&world, &b), rev_b, "Setup2's stock revision is back");

    assert!(h.redo(&world), "redo the update");
    assert_eq!(max_x(&world, &a), 40.0);
    assert_eq!(max_x(&world, &b), 40.0);
    assert!(h.undo(&world), "undo again");
    assert_eq!(max_x(&world, &a), 26.0);
    assert_eq!(max_x(&world, &b), 15.0);
}
