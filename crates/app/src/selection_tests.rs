//! #6894: the selection is session state beside the document. Provenance:
//! CamCraft's own tests over its own types.

use super::Selection;
use crate::commands::{DeleteEntity, History, ImportModel, SelectEntity};
use crate::geometry::{Point3, cube};
use crate::model;
use crate::world::new_world;

fn part(world: &flecs_ecs::prelude::World, history: &mut History, name: &str) {
    history.execute(world, ImportModel::from_mesh(name, cube(Point3::ZERO, Point3::new(2.0, 3.0, 4.0))));
}

#[test]
fn a_select_writes_no_document_and_no_history_step() {
    let world = new_world();
    let mut history = History::default();
    part(&world, &mut history, "a");
    let (top, dirty) = (history.top_id(), history.is_dirty());
    let saved = crate::project::save_text(&world).map_err(|e| e.to_string());
    let mut selection = Selection::new();
    assert!(SelectEntity::new(Some("a")).select(&world, &mut selection));
    assert_eq!(selection.names(&world), ["a"]);
    assert_eq!((history.top_id(), history.is_dirty()), (top, dirty), "a select is no step");
    let with_pick = crate::project::save_text(&world).map_err(|e| e.to_string());
    assert_eq!(saved, with_pick, "the saved document does not hold the selection");
}

#[test]
fn an_unknown_name_clears_and_none_clears() {
    let world = new_world();
    let mut history = History::default();
    part(&world, &mut history, "a");
    let mut selection = Selection::new();
    assert!(SelectEntity::new(Some("a")).select(&world, &mut selection));
    assert!(!SelectEntity::new(Some("nope")).select(&world, &mut selection));
    assert!(selection.is_empty(&world));
    assert!(SelectEntity::new(Some("a")).select(&world, &mut selection));
    assert!(!SelectEntity::new(None).select(&world, &mut selection));
    assert!(selection.is_empty(&world));
}

#[test]
fn a_deleted_pick_drops_out_and_undo_does_not_bring_it_back() {
    let world = new_world();
    let mut history = History::default();
    part(&world, &mut history, "a");
    part(&world, &mut history, "b");
    let mut selection = Selection::new();
    assert!(SelectEntity::new(Some("a")).select(&world, &mut selection));
    assert!(SelectEntity::new(Some("b")).add_to(&world, &mut selection));
    let a = model::find_by_name(&world, "a").expect("a");
    history.execute(&world, DeleteEntity::new(&world, "a").expect("delete"));
    assert!(!selection.is_selected(&world, &a), "a gone entity is never selected");
    assert_eq!(selection.names(&world), ["b"], "only the live pick is read");
    selection.retain_live(&world);
    assert!(history.undo(&world));
    let back = model::find_by_name(&world, "a").expect("undo restores a");
    assert!(!selection.is_selected(&world, &back), "undo restores the entity, not the pick");
    assert_eq!(selection.names(&world), ["b"]);
}

#[test]
fn a_reused_slot_never_inherits_a_stale_pick() {
    let world = new_world();
    let mut selection = Selection::new();
    let a = model::spawn(&world, "a");
    assert!(SelectEntity::new(Some("a")).select(&world, &mut selection));
    model::remove(&world, &a);
    let fresh: Vec<_> = (0..64).map(|i| model::spawn(&world, &format!("n{i}"))).collect();
    assert!(fresh.iter().all(|e| !selection.is_selected(&world, e)), "a recycled id has a new generation");
    assert!(selection.names(&world).is_empty());
    selection.retain_live(&world);
    assert_eq!(selection, Selection::new());
}
