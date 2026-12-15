//! #4596: persistent model-group commands, refusals and exact undo.
//! Provenance: our own Browser document model.

use camcraft_app::commands::{
    CreateModelGroup, DeleteEntity, DeleteModelGroup, History, ImportFixture, ImportModel,
    MoveModel, RenameModelGroup, SetModelGroupMembers, SetWcsFlip, TagFixture,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::model_group;
use camcraft_app::schema::{FixtureDef, Location};
use camcraft_app::world::new_world;

fn names(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn def(
    world: &flecs_ecs::prelude::World,
    key: &str,
) -> Option<camcraft_app::schema::ModelGroupDef> {
    model::find_by_name(world, key).and_then(|entity| model_group::definition_of(world, &entity))
}

fn parts() -> flecs_ecs::prelude::World {
    let world = new_world();
    for name in ["Left", "Right", "Clamp"] {
        let _ = model::spawn(&world, name);
    }
    world
}

#[test]
fn create_rename_and_delete_are_exact_undo_steps() {
    let world = parts();
    let mut history = History::default();
    let create = CreateModelGroup::new(&world, Some("Sheet parts"), &names(&["Left", "Right"]))
        .expect("create");
    let key = create.name().to_owned();
    history.execute(&world, create);
    assert_eq!(key, "ModelGroup1");
    assert_eq!(
        def(&world, &key).expect("group").members,
        names(&["Left", "Right"])
    );
    assert_eq!(
        model_group::group_of_model(&world, "Left")
            .expect("owner")
            .0,
        key
    );

    history.execute(
        &world,
        RenameModelGroup::new(&world, &key, "Selected plates").expect("rename"),
    );
    assert_eq!(
        model_group::group_label(&world, &key).as_deref(),
        Some("Selected plates")
    );
    history.undo(&world);
    assert_eq!(
        model_group::group_label(&world, &key).as_deref(),
        Some("Sheet parts")
    );
    history.redo(&world);
    assert!(model::find_by_name(&world, &key).is_some());

    let before = def(&world, &key);
    history.execute(&world, DeleteModelGroup::new(&world, &key).expect("delete"));
    assert!(model::find_by_name(&world, &key).is_none());
    assert!(model::find_by_name(&world, "Left").is_some());
    history.undo(&world);
    assert_eq!(def(&world, &key), before);
    assert!(model::find_by_name(&world, "Right").is_some());
}

#[test]
fn create_and_set_membership_move_between_groups_as_one_step() {
    let world = parts();
    let mut history = History::default();
    let first =
        CreateModelGroup::new(&world, Some("First"), &names(&["Left", "Right"])).expect("first");
    history.execute(&world, first);
    let second = CreateModelGroup::new(&world, Some("Second"), &names(&["Clamp"])).expect("second");
    history.execute(&world, second);

    history.execute(
        &world,
        SetModelGroupMembers::new(&world, "ModelGroup2", &names(&["Right", "Clamp", "Left"]))
            .expect("move"),
    );
    assert!(
        def(&world, "ModelGroup1")
            .expect("first")
            .members
            .is_empty()
    );
    assert_eq!(
        def(&world, "ModelGroup2").expect("second").members,
        names(&["Right", "Clamp", "Left"])
    );

    history.undo(&world);
    assert_eq!(
        def(&world, "ModelGroup1").expect("first").members,
        names(&["Left", "Right"])
    );
    assert_eq!(
        def(&world, "ModelGroup2").expect("second").members,
        names(&["Clamp"])
    );
    history.redo(&world);
    assert_eq!(model_group::groups(&world).len(), 2);
}

#[test]
fn delete_member_restores_its_exact_membership_index() {
    let world = parts();
    let mut history = History::default();
    history.execute(
        &world,
        CreateModelGroup::new(&world, None, &names(&["Left", "Right", "Clamp"])).expect("group"),
    );
    history.execute(
        &world,
        DeleteEntity::new(&world, "Right").expect("delete member"),
    );
    assert_eq!(
        def(&world, "ModelGroup1").expect("group").members,
        names(&["Left", "Clamp"])
    );
    history.undo(&world);
    assert_eq!(
        def(&world, "ModelGroup1").expect("group").members,
        names(&["Left", "Right", "Clamp"])
    );
    history.redo(&world);
    assert!(model::find_by_name(&world, "Right").is_none());
}

#[test]
fn group_rows_are_not_models_and_generic_delete_restores_them() {
    let world = parts();
    let mut history = History::default();
    history.execute(
        &world,
        CreateModelGroup::new(&world, None, &names(&[])).expect("empty group"),
    );
    let models: Vec<String> = model::model_entities(&world)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(models, names(&["Clamp", "Left", "Right"]));
    let before = def(&world, "ModelGroup1");
    history.execute(
        &world,
        DeleteEntity::new(&world, "ModelGroup1").expect("delete group"),
    );
    assert!(model::find_by_name(&world, "ModelGroup1").is_none());
    history.undo(&world);
    assert_eq!(def(&world, "ModelGroup1"), before);
}

#[test]
fn group_rows_refuse_generic_model_moves() {
    let world = parts();
    let mut history = History::default();
    history.execute(
        &world,
        CreateModelGroup::new(&world, None, &names(&[])).expect("empty group"),
    );
    let moved = MoveModel::new(
        &world,
        "ModelGroup1",
        Location {
            pos: Point3::new(5.0, 0.0, 0.0),
            ..Location::default()
        },
    );
    let error = moved.err().expect("group move is refused");
    assert!(error.to_string().contains("not a part model"), "{error}");
    assert_eq!(
        model::transform_of(
            &world,
            &model::find_by_name(&world, "ModelGroup1").expect("group"),
        ),
        Some(Location::default())
    );
}

#[test]
fn invalid_labels_and_members_are_refused_before_history_changes() {
    let world = parts();
    let duplicate = CreateModelGroup::new(&world, Some("First"), &[]).expect("first");
    let mut history = History::default();
    history.execute(&world, duplicate);
    history.execute(
        &world,
        SetModelGroupMembers::new(&world, "ModelGroup1", &names(&["Left"])).expect("member"),
    );
    for bad in ["", " ", "\u{0007}bad", &"x".repeat(121)] {
        assert!(
            CreateModelGroup::new(&world, Some(bad), &[]).is_err(),
            "{bad:?}"
        );
    }
    assert!(RenameModelGroup::new(&world, "ModelGroup1", "First").is_err());
    let _ = model::spawn(&world, "Sheet parts");
    assert!(CreateModelGroup::new(&world, Some("Sheet parts"), &[]).is_err());

    assert!(CreateModelGroup::new(&world, None, &names(&["Missing"])).is_err());
    assert!(CreateModelGroup::new(&world, None, &names(&["Left", "Left"])).is_err());
    let fixture = model::find_by_name(&world, "Right").expect("fixture");
    fixture.entity_view(&world).set(FixtureDef::default());
    assert!(CreateModelGroup::new(&world, None, &names(&["Right"])).is_err());
    assert!(
        TagFixture::new(&world, "Left", None).is_err(),
        "grouped members cannot become fixtures"
    );
    let import = ImportModel::from_mesh("Left", cube(Point3::ZERO, Point3::new(1.0, 1.0, 1.0)));
    assert!(
        ImportFixture::new(&world, import, None).is_err(),
        "a fixture re-import cannot silently invalidate grouped membership"
    );
    let wcs_name = camcraft_app::setup::wcs_entity_name(&world, None);
    history.execute(
        &world,
        RenameModelGroup::new(&world, "ModelGroup1", &wcs_name).expect("reserve WCS label"),
    );
    assert!(
        SetWcsFlip::for_setup(&world, None, [true, false, false]).is_err(),
        "WCS creation must skip a reserved group label"
    );
    assert!(history.is_dirty());
}

#[test]
fn unchanged_membership_is_refused() {
    let world = parts();
    let mut history = History::default();
    history.execute(
        &world,
        CreateModelGroup::new(&world, Some("Selected"), &names(&["Left"])).expect("group"),
    );
    let err = SetModelGroupMembers::new(&world, "ModelGroup1", &names(&["Left"]))
        .err()
        .expect("same membership");
    assert!(err.to_string().contains("already"), "{err}");
}
