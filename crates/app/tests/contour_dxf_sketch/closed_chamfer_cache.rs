//! Genuine published-head caches must not bypass sketch selection validation.
//! Gate map: covers app::operation (stamp, chamfer_sketch), app::project,
//! app::posting. Provenance: synthetic rectangles and a sharp model box.
//!
//! Record the three fixtures only on c274e77e58049236623c77874a67f0877975cadd,
//! using RECORD_PRE_4649_C274=1 and the producer test below. Never replace
//! their stamps or record them with the fixed selection law.

use super::*;
use camcraft_app::commands::{DeleteEntity, SetOperationGeometry};
use camcraft_app::stock_sim::breaks::breaks_stock_edge;

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn base() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    run(&world, &mut history, SetStock::new(&world,
        StockShape::Box { dx: 60.0, dy: 50.0, dz: 10.0 }, Location::default()), "stock");
    let tool = catalog().into_iter().find(|(name, _)| *name == CHAMFER_TOOL).expect("cone").1;
    run(&world, &mut history, AddTool::new(&world, CHAMFER_TOOL, tool), "cone");
    (world, history)
}

fn drawing(world: &World, history: &mut History, name: &str, text: &str) {
    // A relative input name from the outset; no private path is ever stored.
    run(world, history, ImportDxf::from_bytes(world, None, name, text.as_bytes(),
        &DxfOptions::default()), "synthetic drawing");
}

fn overlap_dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\nfirst\n90\n4\n70\n1\n10\n-15\n20\n-5\n10\n5\n20\n-5\n10\n5\n20\n5\n10\n-15\n20\n5\n\
     0\nLWPOLYLINE\n8\nsecond\n90\n4\n70\n1\n10\n-5\n20\n-5\n10\n15\n20\n-5\n10\n15\n20\n5\n10\n-5\n20\n5\n\
     0\nENDSEC\n0\nEOF\n"
}

fn sketch_world(text: &str, picked: bool) -> (World, History) {
    let (world, mut history) = base();
    drawing(&world, &mut history, "rim.dxf", text);
    let mut params = chamfer_params();
    if let OpParams::Chamfer2D { side, .. } = &mut params { *side = Side::Outside; }
    run(&world, &mut history, CreateOperation::new(&world, "Break", CHAMFER_TOOL,
        SrcRef::Entity("rim".into()), params), "chamfer");
    if picked {
        let (_, profile) = sketch::find(&world, "rim").expect("profile");
        let picks = profile.data.chains().all().map(|chain| GeoSel {
            entity: "rim".into(), feature: FeatureSel::SketchChain(chain.id()),
        }).collect();
        run(&world, &mut history, SetOperationGeometry::new(&world, "Break", picks), "pick chains");
    }
    (world, history)
}

fn model_world() -> (World, History) {
    let (world, mut history) = base();
    history.execute(&world, ImportModel::from_mesh("body", cube(
        Point3::new(-15.0, -10.0, 0.0), Point3::new(15.0, 10.0, 10.0),
    )));
    run(&world, &mut history, CreateOperation::new(&world, "Break", CHAMFER_TOOL,
        SrcRef::Entity("body".into()), chamfer_params()), "model chamfer");
    (world, history)
}

fn assert_no_absolute_strings(value: &Value) {
    match value {
        Value::String(text) => assert!(!Path::new(text).is_absolute()
            && !text.starts_with('\\')
            && !text.as_bytes().get(1).is_some_and(|byte| *byte == b':'),
            "fixture contains an absolute path"),
        Value::Array(values) => values.iter().for_each(assert_no_absolute_strings),
        Value::Object(values) => values.values().for_each(assert_no_absolute_strings),
        _ => {}
    }
}

fn assert_c274_reader(file: &str) {
    let world = new_world();
    project::load(&world, &fixture_path(file)).expect("old build reopens the unchanged fixture");
    let entity = model::find_by_name(&world, "Break").expect("saved operation");
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok);
    assert_eq!(model::toolpath_of(&world, &entity).expect("saved cache").path.moves.len(), 14);
    assert_eq!(post(&world).lines().count(), 32, "published fixture posts on its old reader");
}

#[test]
fn record_the_c274_sketch_chamfer_caches() {
    if std::env::var_os("RECORD_PRE_4649_C274").is_none() {
        return;
    }
    for picked in [false, true] {
        let (world, mut history) = sketch_world(overlap_dxf(), picked);
        let path = generate(&world, &mut history);
        assert_eq!(path.moves.len(), 14, "published path, not a replacement");
        assert_eq!(post(&world).lines().count(), 32, "published normal post");
        let file = if picked { "sketch_chamfer_c274_picked.camproj" }
            else { "sketch_chamfer_c274_whole.camproj" };
        let text = project::save_text(&world).expect("serialize original cache");
        assert_no_absolute_strings(&serde_json::from_str::<Value>(&text).expect("project JSON"));
        project::save(&world, &fixture_path(file)).expect("save original stamp and cache");
        assert_c274_reader(file);
    }
    let (world, mut history) = model_world();
    generate(&world, &mut history);
    assert!(!post(&world).is_empty(), "old model control posts");
    let text = project::save_text(&world).expect("serialize model control");
    assert_no_absolute_strings(&serde_json::from_str::<Value>(&text).expect("model JSON"));
    project::save(&world, &fixture_path("model_chamfer_c274.camproj")).expect("save model control");
}

#[test]
fn published_sketch_caches_are_current_and_post_on_c274() {
    if std::env::var_os("CHECK_PRE_4649_C274").is_none() {
        return;
    }
    for file in ["sketch_chamfer_c274_whole.camproj", "sketch_chamfer_c274_picked.camproj"] {
        assert_c274_reader(file);
    }
}

#[test]
fn published_overlapping_sketch_caches_load_stale_and_cannot_post() {
    for file in ["sketch_chamfer_c274_whole.camproj", "sketch_chamfer_c274_picked.camproj"] {
        let text = std::fs::read_to_string(fixture_path(file))
            .expect("record the genuine c274 fixture in the build turn first");
        let world = new_world();
        project::open(&world, &text).expect("open published cache unchanged");
        let entity = model::find_by_name(&world, "Break").expect("operation");
        assert_eq!(model::toolpath_of(&world, &entity).expect("old cache").path.moves.len(), 14);
        assert_eq!(operation::status_of(&world, &entity), OpStatus::Stale);
        posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
        let message = posting::post_setup_unwritten(&world).expect_err("old cache must not post");
        assert!(message.contains("Break: inputs moved since generation - regenerate before posting"), "{message}");
        let message = GenerateOperation::new(&world, "Break").err().expect("overlap must refuse").to_string();
        assert!(message.contains("first") && message.contains("second")
            && message.contains("sampled boundaries conflict"), "{message}");
    }
}

#[test]
fn published_model_chamfer_saved_before_version_bump_regenerates_the_same_path_and_posts() {
    let world = new_world();
    project::load(&world, &fixture_path("model_chamfer_c274.camproj"))
        .expect("record the genuine c274 model control in the build turn first");
    let entity = model::find_by_name(&world, "Break").expect("model operation");
    let saved_path = model::toolpath_of(&world, &entity).expect("published model path").path;
    assert!(!saved_path.moves.is_empty(), "the unchanged fixture holds a real path");
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Stale,
        "the global generator-output version changed after this cache was saved");
    posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    let message = posting::post_setup_unwritten(&world).expect_err("old-version model cache cannot post");
    assert!(message.contains("Break: inputs moved since generation - regenerate before posting"), "{message}");
    let mut history = History::default();
    run(&world, &mut history, GenerateOperation::new(&world, "Break"), "regenerate model after the version bump");
    assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok);
    let mut regenerated = model::toolpath_of(&world, &entity).expect("regenerated model path").path;
    // #2634: regeneration adds the no-bevel outline note; the cut itself is the same.
    regenerated.notes.retain(|n| !n.contains("the part carries no modelled chamfer"));
    assert_eq!(regenerated, saved_path, "the global stamp version changed, not this model chamfer's path");
    assert!(!post(&world).is_empty());
}

#[test]
fn missing_and_renamed_profiles_cannot_make_the_cache_current() {
    for picked in [false, true] {
        let (world, mut history) = sketch_world(rectangle_dxf(), picked);
        generate(&world, &mut history);
        let entity = model::find_by_name(&world, "Break").expect("operation");
        run(&world, &mut history, DeleteEntity::new(&world, "rim"), "remove old profile name");
        let mut op = model::operation_of(&world, &entity).expect("operation");
        assert!(operation::current_stamp(&world, &op.tool, &op.src, &op.params,
            "Break", op.setup.as_deref()).is_none(), "missing source has no unsalted current stamp");
        assert_eq!(operation::status_of(&world, &entity), OpStatus::Stale);
        if picked { assert!(breaks_stock_edge(&world, &op), "unresolved typed picks remain sketch chamfers"); }
        posting::post_set(&world, &camcraft_app::schema::PostRef::Named("Haas".into()));
        assert!(posting::post_setup_unwritten(&world).is_err(), "missing profile holds the post");
        drawing(&world, &mut history, "renamed-rim.dxf", rectangle_dxf());
        match &mut op.src {
            SrcRef::Entity(name) => *name = "renamed-rim".into(),
            SrcRef::Selection(picks) => {
                for pick in picks { pick.entity = "renamed-rim".into(); }
            }
            SrcRef::Stock => panic!("sketch source"),
        }
        entity.entity_view(&world).set(op.clone());
        assert!(operation::current_stamp(&world, &op.tool, &op.src, &op.params,
            "Break", op.setup.as_deref()).is_some(), "renamed resolved profile still stamps");
        assert!(breaks_stock_edge(&world, &op), "renamed profile still uses the shared sketch predicate");
        assert_eq!(operation::status_of(&world, &entity), OpStatus::Stale, "old named cache is stale");
        assert!(posting::post_setup_unwritten(&world).is_err());
        generate(&world, &mut history);
        assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok);
        assert!(!post(&world).is_empty());
    }
}
