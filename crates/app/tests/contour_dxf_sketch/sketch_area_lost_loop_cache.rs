//! A path cached before #5609 never posts without its island.
//! Gate map: covers app::operation (stamp, area_sketch), app::project, app::posting.
//! Provenance: synthetic ASCII DXF rectangles; the fixture is our own project file.
//!
//! Record the fixture only on main baf2c6ed5b01a5c65c14c2d1b23f1f8d24e4fbc3, before the
//! refusal, using RECORD_PRE_5609_BAF2=1 and the producer test below. Never replace its
//! stamps or record it with the refusal in place.

use super::sketch_area_lost_loop::{dist_to_rect, layer_picks, rect_entity, world_with, FLOOR, ISLAND, OUTER, SAMPLES, UNDER};
use super::*;

/// The three kinds that cut a region of closed chains, with their names in the fixture.
const KINDS: [(&str, OpType); 3] = [("Pocket", OpType::Pocket), ("Adaptive", OpType::Adaptive2D), ("Offset", OpType::Offset2D)];
/// One project with the three operations, each generated without the island.
const LOST: &str = "area_lost_loop_baf2c6e.camproj";

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

/// An area operation 3 mm deep from the top of the stock.
fn area_params(kind: OpType) -> OpParams {
    let mut params = operation::seed_params(kind.ordinal());
    match &mut params {
        OpParams::Pocket { clearance_z, retract_z, top_z, bottom_z, .. }
        | OpParams::Adaptive2D { clearance_z, retract_z, top_z, bottom_z, .. }
        | OpParams::Offset2D { clearance_z, retract_z, top_z, bottom_z, .. } => {
            *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
            *retract_z = Some(Height::of(HeightReference::TopOfStock, 5.0));
            *top_z = Height::of(HeightReference::TopOfStock, 0.0);
            *bottom_z = Height::of(HeightReference::TopOfStock, -3.0);
        }
        _ => {}
    }
    // The 4 mm tool reaches at most 2 mm of band for Offset2D: 1.5 mm stays inside it.
    if let OpParams::Offset2D { stepover, .. } = &mut params {
        *stepover = 1.5;
    }
    params
}

/// The drawing: the outer rectangle and the island, and for `lost` a second loop of the island's layer on its bottom edge.
fn drawing_world(lost: bool) -> (World, History) {
    let mut entities = vec![rect_entity("outer", OUTER), rect_entity("island", ISLAND)];
    if lost {
        entities.push(rect_entity("island", UNDER));
    }
    world_with(&entities)
}

/// The points along the floor feeds of the cached path that lie inside the island's rectangle.
fn points_in_island(world: &World, name: &str) -> usize {
    let entity = model::find_by_name(world, name).expect("operation");
    let cache = model::toolpath_of(world, &entity).expect("cached toolpath");
    let mut inside = 0;
    for m in cache.path.moves.iter().filter(|m| m.kind == MoveKind::Feed && (m.to.z - FLOOR).abs() < 1e-6) {
        for i in 0..=SAMPLES {
            let t = i as f64 / SAMPLES as f64;
            let (x, y) = (m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t);
            inside += usize::from(dist_to_rect(x, y, ISLAND) == 0.0);
        }
    }
    inside
}

fn post_now(world: &World) -> Result<String, String> {
    posting::post_set(world, &camcraft_app::schema::PostRef::Named("Haas".into()));
    posting::post_setup_unwritten(world).map(|posted| posted.program)
}

fn assert_no_absolute_strings(value: &Value) {
    match value {
        Value::String(text) => assert!(
            !Path::new(text).is_absolute() && !text.starts_with('\\') && !text.as_bytes().get(1).is_some_and(|byte| *byte == b':'),
            "fixture contains an absolute path"
        ),
        Value::Array(values) => values.iter().for_each(assert_no_absolute_strings),
        Value::Object(values) => values.values().for_each(assert_no_absolute_strings),
        _ => {}
    }
}

/// On the build that made it, the fixture is current and posts: its caches are genuine.
fn assert_baf2_reader() {
    let world = new_world();
    project::load(&world, &fixture_path(LOST)).expect("the old build reopens the unchanged fixture");
    for (name, _) in KINDS {
        let entity = model::find_by_name(&world, name).expect("saved operation");
        assert_eq!(operation::status_of(&world, &entity), OpStatus::Ok, "{name}");
        assert!(points_in_island(&world, name) > 0, "{name}: the saved path does not cross the island");
    }
    assert!(!post_now(&world).expect("the old build posts the fixture").is_empty());
}

#[test]
fn record_the_pre_5609_area_caches() {
    if std::env::var_os("RECORD_PRE_5609_BAF2").is_none() {
        return;
    }
    let (world, mut history) = drawing_world(true);
    for (name, kind) in KINDS {
        run(&world, &mut history, CreateOperation::new(&world, name, TOOL, SrcRef::Selection(layer_picks()), area_params(kind)), "create");
        run(&world, &mut history, GenerateOperation::new(&world, name), "generate without the island");
        println!("RECORD {name}: {} points of its floor feeds inside the island", points_in_island(&world, name));
    }
    let text = project::save_text(&world).expect("serialize the original caches");
    assert_no_absolute_strings(&serde_json::from_str::<Value>(&text).expect("project JSON"));
    project::save(&world, &fixture_path(LOST)).expect("save the original stamps and caches");
    assert_baf2_reader();
}

#[test]
fn the_pre_5609_area_caches_are_current_and_post_on_baf2() {
    if std::env::var_os("CHECK_PRE_5609_BAF2").is_none() {
        return;
    }
    assert_baf2_reader();
}

#[test]
fn area_caches_made_without_the_island_load_stale_and_cannot_post() {
    let text = std::fs::read_to_string(fixture_path(LOST)).expect("record the genuine baf2c6e fixture first");
    let world = new_world();
    project::open(&world, &text).expect("open the old caches unchanged");
    for (name, _) in KINDS {
        let entity = model::find_by_name(&world, name).expect("operation");
        assert!(points_in_island(&world, name) > 0, "{name}: the old cache is the path through the island");
        assert_eq!(operation::status_of(&world, &entity), OpStatus::Stale, "{name}: an old cache without the island reads current");
    }
    let message = post_now(&world).expect_err("an old cache without the island must not post");
    assert!(message.contains("inputs moved since generation - regenerate before posting"), "{message}");
    for (name, _) in KINDS {
        let why = GenerateOperation::new(&world, name).err().map_or_else(|| "generate was not refused".to_string(), |e| e.to_string());
        assert!(why.contains("unusable geometry on layer 'island'"), "{name}: {why}");
    }
}

#[test]
fn an_area_operation_round_its_island_stays_current_after_save_and_reopen() {
    let (world, mut history) = drawing_world(false);
    for (name, kind) in KINDS {
        run(&world, &mut history, CreateOperation::new(&world, name, TOOL, SrcRef::Selection(layer_picks()), area_params(kind)), "create");
        run(&world, &mut history, GenerateOperation::new(&world, name), "generate round the island");
        assert_eq!(points_in_island(&world, name), 0, "{name}");
    }
    let text = project::save_text(&world).expect("serialize");
    let reopened = new_world();
    project::open(&reopened, &text).expect("reopen");
    for (name, _) in KINDS {
        let entity = model::find_by_name(&reopened, name).expect("operation");
        assert_eq!(operation::status_of(&reopened, &entity), OpStatus::Ok, "{name}: a whole layer's cache went stale");
    }
    assert!(!post_now(&reopened).expect("whole layers post").is_empty());
}
