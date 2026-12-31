//! #4596: project round trips and complete-file model-group refusals.
//! Provenance: our own project format and Browser document model.

use camcraft_app::commands::{CreateModelGroup, History, SetStock};
use camcraft_app::model;
use camcraft_app::model_group;
use camcraft_app::project;
use camcraft_app::schema::FixtureDef;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use serde_json::{Value, json};

fn names(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn group_world(two_groups: bool) -> flecs_ecs::prelude::World {
    let world = new_world();
    for name in ["Left", "Right", "Clamp"] {
        let _ = model::spawn(&world, name);
    }
    let mut history = History::default();
    history.execute(
        &world,
        CreateModelGroup::new(&world, Some("Sheet parts"), &names(&["Right", "Left"]))
            .expect("first group"),
    );
    if two_groups {
        history.execute(
            &world,
            CreateModelGroup::new(&world, Some("Loose parts"), &names(&["Clamp"]))
                .expect("second group"),
        );
    }
    world
}

fn write_value(tag: &str, value: &Value) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "camcraft-model-group-{tag}-{}.camproj",
        std::process::id()
    ));
    std::fs::write(&path, serde_json::to_string_pretty(value).expect("json")).expect("write");
    path
}

fn reject(tag: &str, value: &Value, wanted: &str) {
    let path = write_value(tag, value);
    let error = project::load(&new_world(), &path).expect_err("corrupt group");
    let _ = std::fs::remove_file(path);
    assert!(error.to_string().contains(wanted), "{wanted}: {error}");
}

fn group_row(value: &mut Value, index: usize) -> &mut serde_json::Map<String, Value> {
    value["entities"]
        .as_array_mut()
        .expect("entities")
        .iter_mut()
        .filter(|row| row.get("kind").and_then(Value::as_str) == Some("model_group"))
        .nth(index)
        .expect("group")
        .as_object_mut()
        .expect("row object")
}

#[test]
fn model_groups_round_trip_byte_for_byte_and_keep_old_files_unchanged() {
    let world = group_world(true);
    let path = std::env::temp_dir().join(format!(
        "camcraft-model-group-roundtrip-{}.camproj",
        std::process::id()
    ));
    project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    assert!(text.contains("\"kind\": \"model_group\""), "{text}");
    let before = model_group::groups(&world);
    let back = new_world();
    project::load(&back, &path).expect("load");
    assert_eq!(model_group::groups(&back), before);
    project::save(&back, &path).expect("save back");
    assert_eq!(std::fs::read_to_string(&path).expect("read back"), text);

    let plain = new_world();
    let _ = model::spawn(&plain, "Only model");
    project::save(&plain, &path).expect("save old shape");
    let old = std::fs::read_to_string(&path).expect("read old shape");
    let _ = std::fs::remove_file(path);
    assert!(!old.contains("\"model_group\""), "{old}");
    let old_path = write_value("old-shape", &serde_json::from_str(&old).expect("json"));
    project::load(&new_world(), &old_path).expect("load old shape");
    let _ = std::fs::remove_file(old_path);
}

#[test]
fn invalid_group_names_orders_payloads_and_transform_are_refused() {
    let text = project::save_text(&group_world(true)).expect("save text");
    let base: Value = serde_json::from_str(&text).expect("json");

    let mut value = base.clone();
    group_row(&mut value, 0).insert("name".into(), json!("anything"));
    reject("invalid-key", &value, "canonical ModelGroupN");

    let mut value = base.clone();
    let duplicate = Value::Object(group_row(&mut value, 0).clone());
    value["entities"]
        .as_array_mut()
        .expect("entities")
        .push(duplicate);
    reject("duplicate-key", &value, "duplicated");

    let mut value = base.clone();
    group_row(&mut value, 0).insert("facets".into(), json!([]));
    reject("facets", &value, "not geometry");

    let mut value = base.clone();
    group_row(&mut value, 0).insert("kind".into(), json!("setup"));
    reject("wrong-kind", &value, "model_group");

    let mut value = base.clone();
    group_row(&mut value, 0).insert("translation".into(), json!([1.0, 0.0, 0.0]));
    reject("translation", &value, "non-identity transform");

    let mut value = base.clone();
    group_row(&mut value, 0)
        .get_mut("model_group")
        .expect("payload")["label"] = json!("");
    reject("empty-label", &value, "1-120");

    let mut value = base.clone();
    let first_label = group_row(&mut value, 1)
        .get("model_group")
        .expect("payload")
        .get("label")
        .expect("label")
        .clone();
    group_row(&mut value, 0)
        .get_mut("model_group")
        .expect("payload")["label"] = first_label;
    reject("duplicate-label", &value, "share the label");

    let mut value = base.clone();
    group_row(&mut value, 0)
        .get_mut("model_group")
        .expect("payload")["label"] = json!("Right");
    reject("label-key-conflict", &value, "stable key");

    let mut value = base;
    group_row(&mut value, 1)
        .get_mut("model_group")
        .expect("payload")["order"] = json!(0);
    reject("duplicate-order", &value, "share display order");
}

#[test]
fn a_group_label_cannot_be_claimed_by_a_later_model_key_at_save_time() {
    let world = group_world(false);
    let _ = model::spawn(&world, "Sheet parts");
    let error = project::save_text(&world).expect_err("reserved label");
    assert!(error.to_string().contains("stable key"), "{error}");
}

#[test]
fn a_non_identity_group_transform_is_refused_before_save() {
    let world = group_world(false);
    let entity = model::find_by_name(&world, "ModelGroup1").expect("group");
    model::set_transform(
        &world,
        &entity,
        camcraft_app::schema::Location {
            pos: camcraft_app::geometry::Point3::new(1.0, 0.0, 0.0),
            ..camcraft_app::schema::Location::default()
        },
    );
    let error = project::save_text(&world).expect_err("invalid group transform");
    assert!(
        error.to_string().contains("non-identity transform"),
        "{error}"
    );
}

#[test]
fn invalid_members_and_one_owner_are_refused() {
    let world = group_world(false);
    let mut history = History::default();
    history.execute(
        &world,
        SetStock::new(
            &world,
            StockShape::Box {
                dx: 10.0,
                dy: 10.0,
                dz: 10.0,
            },
            Default::default(),
        )
        .expect("stock"),
    );
    let base: Value =
        serde_json::from_str(&project::save_text(&world).expect("save")).expect("json");

    let mut value = base.clone();
    group_row(&mut value, 0)
        .get_mut("model_group")
        .expect("payload")["members"] = json!(["Missing"]);
    reject("missing-member", &value, "not an ordinary part model");

    let mut value = base.clone();
    group_row(&mut value, 0)
        .get_mut("model_group")
        .expect("payload")["members"] = json!("Stock");
    reject("stock-member-parse", &value, "invalid type");

    let mut value = base.clone();
    group_row(&mut value, 0)
        .get_mut("model_group")
        .expect("payload")["members"] = json!(["Stock"]);
    reject("stock-member", &value, "not an ordinary part model");

    let mut value = base.clone();
    group_row(&mut value, 0)
        .get_mut("model_group")
        .expect("payload")["members"] = json!(["Left", "Left"]);
    reject("repeated-member", &value, "empty or repeated member");

    let mut value = base.clone();
    let extra = json!({
        "name": "ModelGroup9",
        "translation": [0.0, 0.0, 0.0],
        "rotation": [0.0, 0.0, 0.0, 1.0],
        "kind": "model_group",
        "model_group": {
            "label": "Other",
            "order": 9,
            "members": ["Left"]
        }
    });
    value["entities"]
        .as_array_mut()
        .expect("entities")
        .push(extra);
    reject("two-owners", &value, "belongs to model groups");

    let fixture = model::find_by_name(&world, "Right").expect("right");
    fixture.entity_view(&world).set(FixtureDef::default());
    let error = project::save_text(&world).expect_err("fixture membership must not save");
    assert!(
        error.to_string().contains("not an ordinary part model"),
        "{error}"
    );
}

#[test]
fn an_old_reader_refuses_the_unknown_model_group_kind() {
    let text = project::save_text(&group_world(false)).expect("save");
    let unknown = text.replace("\"kind\": \"model_group\"", "\"kind\": \"model_groupx\"");
    let value: Value = serde_json::from_str(&unknown).expect("unknown kind json");
    let path = write_value("unknown-kind", &value);
    let error = project::load(&new_world(), &path).expect_err("unknown kind");
    let _ = std::fs::remove_file(path);
    assert!(error.to_string().contains("model_groupx"), "{error}");
}

fn version(text: &str) -> u64 {
    serde_json::from_str::<Value>(text).expect("json")["version"].as_u64().expect("version")
}

#[test]
fn a_model_group_steps_the_file_version_and_a_plain_file_keeps_it() {
    let text = project::save_text(&group_world(false)).expect("save");
    assert_eq!(version(&text), u64::from(project::MODEL_GROUP_PROJECT_VERSION), "a group steps the file");
    let back = new_world();
    project::open(&back, &text).expect("open");
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-identical round trip");
    let plain = new_world();
    let _ = model::spawn(&plain, "Only model");
    let plain = project::save_text(&plain).expect("save plain");
    assert_eq!(version(&plain), u64::from(project::PROJECT_VERSION), "no group, no step");
}

#[test]
fn an_older_reader_refuses_a_model_group_file_by_its_version() {
    // The group step stands above every version that a reader without
    // groups accepts: the unconditional version and the v89 and v90 steps.
    const { assert!(project::MODEL_GROUP_PROJECT_VERSION > project::PROJECT_VERSION) };
    const { assert!(project::MODEL_GROUP_PROJECT_VERSION > project::TRUNNION_MOUNT_PROJECT_VERSION) };
    const { assert!(project::MODEL_GROUP_PROJECT_VERSION > project::CONTOUR_FINISH_PROJECT_VERSION) };
    const { assert!(project::NEWEST_PROJECT_VERSION >= project::MODEL_GROUP_PROJECT_VERSION) };
    // A reader refuses a version above its newest with the version
    // refusal: the same group file one step past this build's newest.
    let text = project::save_text(&group_world(false)).expect("save");
    let mut doc: Value = serde_json::from_str(&text).expect("json");
    let future = project::NEWEST_PROJECT_VERSION + 1;
    doc["version"] = future.into();
    match project::open(&new_world(), &doc.to_string()) {
        Err(project::ProjectError::UnsupportedVersion(v)) if v == future => {}
        other => panic!("expected UnsupportedVersion({future}), got {other:?}"),
    }
}

#[test]
fn model_groups_and_floor_stock_keep_both_records_and_the_highest_version() {
    use camcraft_app::commands::{AddTool, CreateOperation};
    use camcraft_app::operation::{OpParams, OpType, SrcRef, seed_params};
    use camcraft_app::tools::catalog;
    let floor_v = u64::from(project::FLOOR_STOCK_PROJECT_VERSION);
    for (group, floor_stock, expected) in [
        (true, 0.0, u64::from(project::MODEL_GROUP_PROJECT_VERSION)),
        (false, 0.5, floor_v),
        (true, 0.5, floor_v),
    ] {
        let world = if group {
            group_world(false)
        } else {
            new_world()
        };
        let mut history = History::default();
        history.execute(
            &world,
            SetStock::new(
                &world,
                StockShape::Box {
                    dx: 60.0,
                    dy: 50.0,
                    dz: 10.0,
                },
                Default::default(),
            )
            .expect("stock"),
        );
        let tool = catalog()
            .into_iter()
            .find(|(name, _)| *name == "EM-0600-4FL")
            .map(|(_, tool)| tool)
            .expect("catalog tool");
        history.execute(
            &world,
            AddTool::new(&world, "EM-0600-4FL", tool).expect("tool"),
        );
        let mut params = seed_params(OpType::Contour.ordinal());
        let OpParams::Contour {
            floor_stock: value, ..
        } = &mut params
        else {
            panic!("contour")
        };
        *value = floor_stock;
        history.execute(
            &world,
            CreateOperation::new(&world, "Cut", "EM-0600-4FL", SrcRef::Stock, params.clone())
                .expect("operation"),
        );
        let groups = model_group::groups(&world);
        let text = project::save_text(&world).expect("save");
        assert_eq!(version(&text), expected);
        let back = new_world();
        project::open(&back, &text).expect("open combined records");
        assert_eq!(model_group::groups(&back), groups);
        let entity = model::find_by_name(&back, "Cut").expect("operation entity");
        assert_eq!(
            model::operation_of(&back, &entity)
                .expect("operation")
                .params,
            params
        );
        assert_eq!(project::save_text(&back).expect("save again"), text);
    }
}
