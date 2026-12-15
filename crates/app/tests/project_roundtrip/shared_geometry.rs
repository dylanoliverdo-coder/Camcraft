//! #5985 slice 1: shared geometry rows, their version step and the
//! complete-file refusals; a project without geometries is unchanged.
//! Provenance: our own project format (design note 5985).

use camcraft_app::commands::{CreateGeometry, History, ImportModel};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::project;
use camcraft_app::shared_geometry;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use serde_json::{Value, json};

fn part_world() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    history.execute(
        &world,
        ImportModel::from_mesh("Part", cube(Point3::ZERO, Point3::new(10.0, 10.0, 10.0))),
    );
    (world, history)
}

fn faces(world: &World) -> Vec<GeoSel> {
    let entity = model::find_by_name(world, "Part").expect("part");
    let features = model::features_of(world, &entity).expect("features");
    features
        .faces
        .iter()
        .map(|face| GeoSel { entity: "Part".into(), feature: FeatureSel::Face(face.id) })
        .collect()
}

/// A part and two geometries: "Pocket A" (two faces) and "Top" (one).
fn geometry_world() -> World {
    let (world, mut history) = part_world();
    let picks = faces(&world);
    history.execute(
        &world,
        CreateGeometry::new(&world, Some("Pocket A"), &picks[..2]).expect("first"),
    );
    history.execute(&world, CreateGeometry::new(&world, Some("Top"), &picks[2..3]).expect("second"));
    world
}

fn version(text: &str) -> u64 {
    serde_json::from_str::<Value>(text).expect("json")["version"].as_u64().expect("version")
}

fn geometry_rows(doc: &mut Value) -> Vec<&mut serde_json::Map<String, Value>> {
    doc["entities"]
        .as_array_mut()
        .expect("entities")
        .iter_mut()
        .filter(|row| row.get("kind").and_then(Value::as_str) == Some("geometry"))
        .filter_map(Value::as_object_mut)
        .collect()
}

fn refused(doc: &Value, wanted: &str) {
    match project::open(&new_world(), &doc.to_string()) {
        Ok(()) => panic!("expected a refusal naming {wanted:?}"),
        Err(error) => assert!(error.to_string().contains(wanted), "{wanted}: {error}"),
    }
}

#[test]
fn geometries_round_trip_byte_for_byte_and_step_the_version() {
    let world = geometry_world();
    let text = project::save_text(&world).expect("save");
    assert!(text.contains("\"kind\": \"geometry\""), "{text}");
    assert_eq!(version(&text), u64::from(project::SHARED_GEOMETRY_PROJECT_VERSION), "a geometry steps the file");
    let before = shared_geometry::geometries(&world);
    assert_eq!(before.len(), 2);
    let back = new_world();
    project::open(&back, &text).expect("open");
    assert_eq!(shared_geometry::geometries(&back), before, "labels, orders and picks come back");
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-identical round trip");
}

#[test]
fn a_file_without_geometries_keeps_its_shape_and_version() {
    let (world, _) = part_world();
    let text = project::save_text(&world).expect("save plain");
    assert_eq!(version(&text), u64::from(project::PROJECT_VERSION), "no geometry, no step");
    assert!(!text.contains("\"kind\": \"geometry\""), "{text}");
    let doc: Value = serde_json::from_str(&text).expect("json");
    let rows = doc["entities"].as_array().expect("entities");
    assert!(rows.iter().all(|row| row.get("geometry").is_none()), "no geometry record on any row");
}

/// The committed example: a project saved before shared geometries exist
/// (with selection picks on its operations) opens with no geometry, saves
/// without the step, and reads back byte for byte.
#[test]
fn a_committed_project_without_geometries_loads_and_saves_as_before() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/first-router-part.camproj");
    let shipped = std::fs::read_to_string(path).expect("read the example");
    assert!(shipped.contains("\"selection\""), "the example holds selection picks");
    let world = new_world();
    project::open(&world, &shipped).expect("the shipped file loads");
    assert!(shared_geometry::geometries(&world).is_empty(), "no geometry is made at load");
    let text = project::save_text(&world).expect("save");
    assert!(!text.contains("\"kind\": \"geometry\""));
    assert!(version(&text) < u64::from(project::SHARED_GEOMETRY_PROJECT_VERSION), "no step");
    let back = new_world();
    project::open(&back, &text).expect("reopen");
    assert!(shared_geometry::geometries(&back).is_empty());
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-identical");
}

#[test]
fn an_older_reader_refuses_a_geometry_file_by_its_version() {
    const { assert!(project::SHARED_GEOMETRY_PROJECT_VERSION > project::PROJECT_VERSION) };
    const { assert!(project::SHARED_GEOMETRY_PROJECT_VERSION > project::COARSE_CAUSE_PROJECT_VERSION) };
    const { assert!(project::SHARED_GEOMETRY_PROJECT_VERSION > project::PREDRILLED_ONLY_PROJECT_VERSION) };
    const { assert!(project::SHARED_GEOMETRY_PROJECT_VERSION > project::RETRACT_FEED_PROJECT_VERSION) };
    const { assert!(project::SHARED_GEOMETRY_PROJECT_VERSION > project::MODEL_GROUP_PROJECT_VERSION) };
    const { assert!(project::NEWEST_PROJECT_VERSION >= project::SHARED_GEOMETRY_PROJECT_VERSION) };
    let text = project::save_text(&geometry_world()).expect("save");
    let mut doc: Value = serde_json::from_str(&text).expect("json");
    let future = project::NEWEST_PROJECT_VERSION + 1;
    doc["version"] = future.into();
    match project::open(&new_world(), &doc.to_string()) {
        Err(project::ProjectError::UnsupportedVersion(v)) if v == future => {}
        other => panic!("expected UnsupportedVersion({future}), got {other:?}"),
    }
    let unknown = text.replace("\"kind\": \"geometry\"", "\"kind\": \"geometryx\"");
    let error = project::open(&new_world(), &unknown).expect_err("unknown kind");
    assert!(error.to_string().contains("geometryx"), "{error}");
}

#[test]
fn corrupt_geometry_rows_are_refused_by_name() {
    let text = project::save_text(&geometry_world()).expect("save");
    let base: Value = serde_json::from_str(&text).expect("json");
    let edit = |change: &dyn Fn(&mut Value)| {
        let mut doc = base.clone();
        change(&mut doc);
        doc
    };
    let row = |doc: &mut Value, i: usize, key: &str, value: Value| {
        geometry_rows(doc)[i].insert(key.into(), value);
    };
    refused(
        &edit(&|d| geometry_rows(d)[0]["geometry"]["items"] = json!([])),
        "geometry 'Geometry1' has no picks",
    );
    refused(
        &edit(&|d| {
            let first = geometry_rows(d)[0]["geometry"]["items"][0].clone();
            geometry_rows(d)[0]["geometry"]["items"][1] = first;
        }),
        "names the same pick twice",
    );
    refused(
        &edit(&|d| geometry_rows(d)[0]["geometry"]["items"][0]["entity"] = json!("")),
        "a pick that names no entity",
    );
    refused(&edit(&|d| row(d, 0, "name", json!("Geometry01"))), "not a canonical GeometryN");
    refused(&edit(&|d| geometry_rows(d)[0]["geometry"]["label"] = json!(" ")), "printable");
    refused(&edit(&|d| geometry_rows(d)[1]["geometry"]["label"] = json!("Pocket A")), "share the label");
    refused(&edit(&|d| geometry_rows(d)[1]["geometry"]["label"] = json!("Part")), "uses stable key 'Part'");
    refused(&edit(&|d| geometry_rows(d)[1]["geometry"]["order"] = json!(0)), "share display order");
    refused(&edit(&|d| row(d, 0, "translation", json!([1.0, 0.0, 0.0]))), "non-identity transform");
    // A payload of another kind on a geometry row (allow-list in `foreign_payload_key`).
    refused(&edit(&|d| row(d, 0, "rev", json!(3))), "is a geometry, not a model or another document kind");
    refused(&edit(&|d| row(d, 0, "raw_stock_only", json!(true))), "is a geometry, not a model or another document kind");
    // Allow-list: every key that any other row of the file writes is refused
    // on a geometry row, so a field added later is covered without a name.
    let foreign: Vec<(String, Value)> = base["entities"]
        .as_array()
        .expect("entities")
        .iter()
        .filter(|r| r.get("kind").and_then(Value::as_str) != Some("geometry"))
        .filter_map(Value::as_object)
        .flat_map(|r| r.iter().map(|(k, v)| (k.clone(), v.clone())))
        .filter(|(k, _)| !["name", "translation", "rotation", "kind", "geometry"].contains(&k.as_str()))
        .collect();
    // (another row check may name it first, so the pin is: refused, by the row's name)
    let more = [("file_tolerance", json!(true)), ("fidelity_unknown", json!(true)), ("coarse_mm", json!(0.1))]
        .map(|(key, value)| (key.to_string(), value));
    for (key, value) in more.into_iter().chain(foreign) {
        refused(&edit(&|d| row(d, 0, &key, value.clone())), "Geometry1");
    }
    // The same stable key twice, with its own label and order.
    refused(
        &edit(&|d| {
            let mut copy = Value::Object(geometry_rows(d)[0].clone());
            copy["geometry"]["label"] = json!("Copy");
            copy["geometry"]["order"] = json!(7);
            d["entities"].as_array_mut().expect("entities").push(copy);
        }),
        "geometry stable key 'Geometry1' is duplicated in the file",
    );
    refused(
        &edit(&|d| {
            geometry_rows(d)[0].remove("geometry");
        }),
        "is a geometry without its geometry record",
    );
    refused(
        &edit(&|d| {
            let record = geometry_rows(d)[0]["geometry"].clone();
            let part = d["entities"]
                .as_array_mut()
                .expect("entities")
                .iter_mut()
                .find(|r| r["name"] == "Part")
                .expect("part row");
            part["geometry"] = record;
        }),
        "carries a geometry record but is not a geometry",
    );
}
