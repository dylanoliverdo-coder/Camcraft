//! #5985 slice 1: shared geometry commands, refusals and exact undo.
//! Provenance: our own document model (design note 5985).

use camcraft_app::commands::{
    CommandError, CreateGeometry, DeleteEntity, DeleteGeometry, History, ImportModel,
    RenameGeometry,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::schema::GeometryDef;
use camcraft_app::shared_geometry;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn part() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    history.execute(
        &world,
        ImportModel::from_mesh("Part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 10.0))),
    );
    (world, history)
}

/// The first `n` faces of the part, as picks.
fn faces(world: &World, n: usize) -> Vec<GeoSel> {
    let entity = model::find_by_name(world, "Part").expect("part");
    let features = model::features_of(world, &entity).expect("features");
    assert!(features.faces.len() >= n, "the cube has {} faces", features.faces.len());
    features
        .faces
        .iter()
        .take(n)
        .map(|face| GeoSel {
            entity: "Part".into(),
            feature: FeatureSel::Face(face.id),
        })
        .collect()
}

fn def(world: &World, key: &str) -> Option<GeometryDef> {
    shared_geometry::geometry(world, key)
}

#[test]
fn create_rename_and_delete_are_exact_undo_steps() {
    let (world, mut history) = part();
    let picks = faces(&world, 2);
    let repeated = vec![picks[0].clone(), picks[1].clone(), picks[0].clone()];
    let create = CreateGeometry::new(&world, Some("  Pocket A "), &repeated).expect("create");
    let key = create.name().to_owned();
    history.execute(&world, create);
    assert_eq!(key, "Geometry1");
    let made = def(&world, &key).expect("geometry");
    assert_eq!(made.label, "Pocket A", "the label is trimmed");
    assert_eq!(made.items, picks, "an exact repeat is dropped, the order kept");
    assert_eq!(made.order, 0);

    history.undo(&world);
    assert!(model::find_by_name(&world, &key).is_none(), "undo removes the geometry");
    history.redo(&world);
    assert_eq!(def(&world, &key).as_ref(), Some(&made), "redo restores it exactly");

    history.execute(
        &world,
        RenameGeometry::new(&world, &key, "Floor faces").expect("rename"),
    );
    assert_eq!(def(&world, &key).expect("renamed").label, "Floor faces");
    assert_eq!(def(&world, &key).expect("renamed").items, picks, "rename keeps the picks");
    history.undo(&world);
    assert_eq!(def(&world, &key).as_ref(), Some(&made));
    history.redo(&world);
    let renamed = def(&world, &key).expect("renamed again");

    history.execute(&world, DeleteGeometry::new(&world, &key).expect("delete"));
    assert!(model::find_by_name(&world, &key).is_none());
    assert!(model::find_by_name(&world, "Part").is_some(), "the picked model stays");
    history.undo(&world);
    assert_eq!(def(&world, &key), Some(renamed), "undo of the delete restores the picks");
    history.redo(&world);
    assert!(shared_geometry::geometries(&world).is_empty());
}

#[test]
fn keys_skip_taken_names_and_orders_count_up() {
    let (world, mut history) = part();
    let _ = model::spawn(&world, "Geometry1");
    let picks = faces(&world, 2);
    let first = CreateGeometry::new(&world, Some("Outer"), &picks[..1]).expect("first");
    assert_eq!(first.name(), "Geometry2", "a taken key is skipped");
    history.execute(&world, first);
    let second = CreateGeometry::new(&world, None, &picks[1..]).expect("second");
    assert_eq!(second.name(), "Geometry3");
    history.execute(&world, second);
    let rows = shared_geometry::geometries(&world);
    let listed: Vec<(&str, &str, u32)> =
        rows.iter().map(|(key, d)| (key.as_str(), d.label.as_str(), d.order)).collect();
    assert_eq!(
        listed,
        vec![("Geometry2", "Outer", 0), ("Geometry3", "Geometry3", 1)],
        "no label names the geometry by its key; orders count up"
    );
    assert!(!model::name_is_free(&world, "Outer"), "a geometry label is not a free name");
}

#[test]
fn a_geometry_is_not_a_model_and_generic_delete_restores_it() {
    let (world, mut history) = part();
    let picks = faces(&world, 1);
    history.execute(&world, CreateGeometry::new(&world, Some("Top"), &picks).expect("create"));
    let entity = model::find_by_name(&world, "Geometry1").expect("geometry entity");
    assert!(!model::is_model(&world, &entity), "a pick list is not a body");
    let models: Vec<String> = model::model_entities(&world).into_iter().map(|(n, _)| n).collect();
    assert_eq!(models, vec!["Part".to_owned()]);
    let before = def(&world, "Geometry1");
    history.execute(&world, DeleteEntity::new(&world, "Geometry1").expect("delete"));
    assert!(model::find_by_name(&world, "Geometry1").is_none());
    history.undo(&world);
    assert_eq!(def(&world, "Geometry1"), before, "generic delete undo keeps the picks");
}

#[test]
fn bad_picks_and_names_are_refused_before_history_changes() {
    let (world, mut history) = part();
    let picks = faces(&world, 1);
    let refused = |result: Result<CreateGeometry, CommandError>| match result {
        Ok(_) => panic!("expected a refusal"),
        Err(error) => error,
    };

    let empty = refused(CreateGeometry::new(&world, Some("Empty"), &[]));
    assert!(matches!(empty, CommandError::Invalid(ref t) if t.contains("at least one")), "{empty}");
    let missing = GeoSel { entity: "Nowhere".into(), feature: picks[0].feature.clone() };
    let gone = refused(CreateGeometry::new(&world, Some("Gone"), &[missing]));
    assert!(matches!(gone, CommandError::NotFound(ref n) if n == "Nowhere"), "{gone}");
    let lost = GeoSel { entity: "Part".into(), feature: FeatureSel::Face(u64::MAX) };
    let lost = refused(CreateGeometry::new(&world, Some("Lost"), &[lost]));
    assert!(matches!(lost, CommandError::Invalid(ref t) if t.contains("not in the model")), "{lost}");
    let sketch_on_model = GeoSel { entity: "Part".into(), feature: FeatureSel::SketchLayer("0".into()) };
    assert!(matches!(
        refused(CreateGeometry::new(&world, None, &[sketch_on_model])),
        CommandError::Invalid(_)
    ));
    let long = "x".repeat(121);
    for bad in ["", "   ", "tab\there", long.as_str()] {
        let error = refused(CreateGeometry::new(&world, Some(bad), &picks));
        assert!(matches!(error, CommandError::Invalid(ref t) if t.contains("printable")), "{bad:?}: {error}");
    }
    let clash = refused(CreateGeometry::new(&world, Some("Part"), &picks));
    assert!(matches!(clash, CommandError::NameConflict(ref n) if n == "Part"), "{clash}");
    assert!(shared_geometry::geometries(&world).is_empty(), "no refusal wrote anything");

    history.execute(&world, CreateGeometry::new(&world, Some("Top"), &picks).expect("create"));
    let twice = refused(CreateGeometry::new(&world, Some("Top"), &picks));
    assert!(matches!(twice, CommandError::NameConflict(ref n) if n == "Top"), "{twice}");
    let by_key = refused(CreateGeometry::new(&world, Some("Geometry1"), &picks));
    assert!(matches!(by_key, CommandError::NameConflict(_)), "{by_key}");

    let same = RenameGeometry::new(&world, "Geometry1", "Top").err().expect("unchanged");
    assert!(matches!(same, CommandError::Invalid(ref t) if t.contains("already has that name")), "{same}");
    let onto_model = RenameGeometry::new(&world, "Geometry1", "Part").err().expect("model key");
    assert!(matches!(onto_model, CommandError::NameConflict(_)), "{onto_model}");
    let not_one = RenameGeometry::new(&world, "Part", "Other").err().expect("not a geometry");
    assert!(matches!(not_one, CommandError::Invalid(ref t) if t.contains("is not a geometry")), "{not_one}");
    let unknown = DeleteGeometry::new(&world, "Geometry9").err().expect("unknown");
    assert!(matches!(unknown, CommandError::NotFound(_)), "{unknown}");
    let model_row = DeleteGeometry::new(&world, "Part").err().expect("a model");
    assert!(matches!(model_row, CommandError::Invalid(_)), "{model_row}");
    assert_eq!(def(&world, "Geometry1").expect("kept").label, "Top");
}
