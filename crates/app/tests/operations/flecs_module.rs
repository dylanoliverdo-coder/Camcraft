//! Provenance: our regression for the public Flecs module import API (#5510).
//! Gate map: app::world, flecs_ecs::addons::module.

use camcraft_app::world::new_world;
use flecs_ecs::addons::units::Units;
use flecs_ecs::prelude::IdOperations;

#[test]
fn flecs_module_import_preserves_identity_on_repeated_import() {
    let world = new_world();
    let first = world.import::<Units>();
    let second = world.import::<Units>();

    assert!(first.is_alive());
    assert!(second.is_alive());
    assert_eq!(first.id(), second.id());
}
