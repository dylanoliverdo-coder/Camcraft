//! Recipe regression for the typed pre-drilled entry point (#1449): the
//! point is a source XY and "the hole exists" is the user's word for that
//! one operation, so a recipe that holds it is refused as saved geometry.
//! Gate map: covers app::commands::operation::recipe.
//! Provenance: original fixtures and command contracts.

use super::*;
use camcraft_app::links::TypedHole;
use camcraft_app::operation::{OpType, seed_params};

fn pocket_recipe(typed: Option<TypedHole>) -> CutRecipe {
    let mut params = seed_params(OpType::Pocket.ordinal());
    if let Some(l) = params.links_mut() {
        l.approach.predrilled = true;
        l.approach.typed_hole = typed;
    }
    CutRecipe {
        name: "Typed hole recipe".into(),
        tool: TOOL.into(),
        material: None,
        params,
        spindle_rpm: None, open_feeds: Default::default(),
    }
}

#[test]
fn cut_recipe_refuses_a_saved_typed_pre_drilled_point() {
    let (world, _) = job();
    let hole = TypedHole { x: 0.0, y: 0.0, diameter: 8.0, bottom_z: 0.0, exists: true };
    let recipe = pocket_recipe(Some(hole));
    let err = ApplyCutRecipe::new(&world, &recipe, "New", SrcRef::Stock)
        .err()
        .expect("a typed hole is refused")
        .to_string();
    assert!(err.contains("Typed hole recipe") && err.contains("saved geometry"), "{err}");
    assert!(model::find_by_name(&world, "New").is_none(), "a refused recipe makes no operation");
}

#[test]
fn cut_recipe_applies_pre_drilled_entry_without_a_typed_point() {
    let (world, mut history) = job();
    let recipe = pocket_recipe(None);
    let cmd = ApplyCutRecipe::new(&world, &recipe, "New", SrcRef::Stock).expect("no typed point: applies");
    history.execute(&world, cmd);
    assert!(model::find_by_name(&world, "New").is_some());
}
