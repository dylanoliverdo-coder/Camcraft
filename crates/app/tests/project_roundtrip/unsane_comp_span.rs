//! Pin #9714: a saved project with an unsane compensation span must not
//! silently drop the span on load and post with missing G41/G42.
//! Instead, the loader drops the unsane record, clears the operation stamp
//! so the operation reads `Stale`, and records a load note.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{
    AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::links::{Approach, Compensation, Links};
use camcraft_app::machining2d::{Lead, Side};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpStatus, SrcRef};
use camcraft_app::post::{cnc, engine};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

fn fanuc_post() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/posts/fanuc.cps");
    std::fs::read_to_string(path).expect("fanuc post script")
}

fn contour_params(comp: Compensation) -> OpParams {
    OpParams::Contour {
        floor_stock: 0.0,
        tilt: None,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(10.0),
        retract_z: Height::fixed(8.0),
        top_z: Height::fixed(5.0),
        bottom_z: Height::fixed(0.0),
        stepdown: 1.25,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Auto,
        lead: Lead::Perpendicular { length: 6.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links: Links {
            approach: Approach { compensation: comp, ..Approach::DEFAULT },
            ..Links::PLANAR
        },
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    }
}

/// One 10x10x5 box cut in four 1.25 mm levels -> 4 compensated rings.
fn four_ring_contour_world(comp: Compensation) -> World {
    let world = new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 100.0, dy: 100.0, dz: 5.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let tool = catalog()
        .into_iter()
        .find(|(n, _)| *n == "EM-0600-4FL")
        .map(|(_, t)| t)
        .expect("catalog tool");
    history.execute(&world, AddTool::new(&world, "EM-0600-4FL", tool).expect("tool"));
    let mesh = cube(Point3::ZERO, Point3::new(10.0, 10.0, 5.0));
    history.execute(&world, ImportModel::from_mesh("part", mesh));
    let cmd = CreateOperation::new(
        &world,
        "Contour1",
        "EM-0600-4FL",
        SrcRef::Entity("part".into()),
        contour_params(comp),
    );
    history.execute(&world, cmd.expect("create contour"));
    history.execute(&world, GenerateOperation::new(&world, "Contour1").expect("generate"));
    let op = model::find_by_name(&world, "Contour1").expect("op");
    let cache = model::toolpath_of(&world, &op).expect("cache");
    assert_eq!(cache.path.comps.len(), 4, "four levels = 4 comp spans");
    assert!(cache.path.comps.iter().all(|c| c.is_sane(&cache.path.moves)));
    world
}

/// Shift move indices of spans 1..4 so 1 span stays sane and 3 become unsane,
/// matching the #9442 fault saved in a `.camproj` file.
fn corrupt_three_comp_spans(world: &World) {
    let op = model::find_by_name(world, "Contour1").expect("op");
    let mut cache = model::toolpath_of(world, &op).expect("cache");
    for span in cache.path.comps.iter_mut().skip(1) {
        span.first += 1;
        span.last += 1;
    }
    assert!(cache.path.comps[0].is_sane(&cache.path.moves));
    assert!(cache.path.comps[1..].iter().all(|c| !c.is_sane(&cache.path.moves)));
    op.entity_view(world).set(cache);
}

#[test]
fn unsane_comp_spans_mark_operation_stale_and_refuse_post_after_load() {
    for comp in [Compensation::Control, Compensation::Wear] {
        let world = four_ring_contour_world(comp);
        corrupt_three_comp_spans(&world);

        // Before save: post refuses because 3 of 4 spans do not chain onto their moves.
        let before_err = posting::post_hold(&world, false)
            .expect_err("unsane spans must be refused before save");
        assert!(
            before_err.contains("a compensated span did not chain onto its moves"),
            "{comp:?}: {before_err}"
        );

        let saved = project::save_text(&world).expect("save project");
        let reloaded = new_world();
        let notes = project::open_noted(&reloaded, &saved).expect("project still opens");
        assert!(
            notes.iter().any(|n| n.contains("Contour1") && n.contains("compensation spans")),
            "{comp:?}: expected load note naming dropped compensation spans, got {notes:?}"
        );

        let op = model::find_by_name(&reloaded, "Contour1").expect("op");
        assert_eq!(
            operation::status_of(&reloaded, &op),
            OpStatus::Stale,
            "{comp:?}: operation with dropped comp spans must read Stale"
        );

        // After load: post must still refuse instead of emitting 1 G41 without warning.
        let after_err = posting::post_hold(&reloaded, false)
            .expect_err("reloaded operation with dropped comp spans must not post");
        assert!(
            after_err.contains("Contour1"),
            "{comp:?}: refusal must name the operation: {after_err}"
        );
        assert!(
            posting::stream_records(&reloaded).is_err(),
            "{comp:?}: stream_records must also refuse the stale operation"
        );

        // Saving and reloading again without regenerating still keeps the op Stale.
        let resaved = project::save_text(&reloaded).expect("resave stale project");
        let reloaded_again = new_world();
        project::open(&reloaded_again, &resaved).expect("reopen stale project");
        let op_again = model::find_by_name(&reloaded_again, "Contour1").expect("op");
        assert_eq!(
            operation::status_of(&reloaded_again, &op_again),
            OpStatus::Stale,
            "{comp:?}: resaved operation must stay Stale until regenerated"
        );
        assert!(
            posting::post_hold(&reloaded_again, false).is_err(),
            "{comp:?}: resaved stale operation must still refuse post"
        );

        // Regenerating after load restores all 4 sane spans and posts cleanly with 4 G41s.
        let mut history = History::default();
        history.execute(&reloaded, GenerateOperation::new(&reloaded, "Contour1").expect("regen"));
        assert_eq!(operation::status_of(&reloaded, &op), OpStatus::Ok);
        let cache = model::toolpath_of(&reloaded, &op).expect("cache");
        assert_eq!(cache.path.comps.len(), 4);
        let text = cnc::serialize(&posting::stream_records(&reloaded).expect("streams"));
        let out = engine::run(&fanuc_post(), &posting::machine_value(&reloaded), &text)
            .expect("fanuc post");
        assert!(out.warnings.is_empty(), "{comp:?}: {:?}", out.warnings);
        assert_eq!(out.program.matches("G41 ").count(), 4, "{comp:?}: {}", out.program);
    }
}

#[test]
fn valid_comp_spans_roundtrip_cleanly_and_post_all_four_rings() {
    for comp in [Compensation::Control, Compensation::Wear] {
        let world = four_ring_contour_world(comp);
        let before_text = cnc::serialize(&posting::stream_records(&world).expect("streams before"));
        let before = engine::run(&fanuc_post(), &posting::machine_value(&world), &before_text)
            .expect("fanuc post before");
        assert!(before.warnings.is_empty(), "{comp:?}: {:?}", before.warnings);
        assert_eq!(before.program.matches("G41 ").count(), 4, "{comp:?}: {}", before.program);

        let saved = project::save_text(&world).expect("save project");

        let reloaded = new_world();
        let notes = project::open_noted(&reloaded, &saved).expect("open project");
        assert!(notes.is_empty(), "{comp:?}: valid comp spans produce no load notes: {notes:?}");

        let op = model::find_by_name(&reloaded, "Contour1").expect("op");
        assert_eq!(operation::status_of(&reloaded, &op), OpStatus::Ok);
        let cache = model::toolpath_of(&reloaded, &op).expect("cache");
        assert_eq!(cache.path.comps.len(), 4);

        let after_text = cnc::serialize(&posting::stream_records(&reloaded).expect("streams after"));
        let after = engine::run(&fanuc_post(), &posting::machine_value(&reloaded), &after_text)
            .expect("fanuc post after");
        assert!(after.warnings.is_empty(), "{comp:?}: {:?}", after.warnings);
        assert_eq!(after.program, before.program, "{comp:?}: program must match byte for byte");
        assert_eq!(after.program.matches("G41 ").count(), 4, "{comp:?}: {}", after.program);
    }
}

#[test]
fn duplicate_comp_span_marks_operation_stale_and_refuses_post_after_load() {
    for comp in [Compensation::Control, Compensation::Wear] {
        let world = four_ring_contour_world(comp);
        let op = model::find_by_name(&world, "Contour1").expect("op");
        let mut cache = model::toolpath_of(&world, &op).expect("cache");
        let dup = cache.path.comps[0].clone();
        cache.path.comps.push(dup);
        assert_eq!(cache.path.comps.len(), 5);
        assert!(cache.path.comps.iter().all(|c| c.is_sane(&cache.path.moves)));
        op.entity_view(&world).set(cache);

        let saved = project::save_text(&world).expect("save project");
        let reloaded = new_world();
        let notes = project::open_noted(&reloaded, &saved).expect("project still opens");
        assert!(
            notes.iter().any(|n| n.contains("Contour1") && n.contains("compensation spans")),
            "{comp:?}: expected load note naming dropped compensation spans, got {notes:?}"
        );

        let op = model::find_by_name(&reloaded, "Contour1").expect("op");
        assert_eq!(
            operation::status_of(&reloaded, &op),
            OpStatus::Stale,
            "{comp:?}: operation with duplicate comp span must read Stale"
        );
        let reloaded_cache = model::toolpath_of(&reloaded, &op).expect("reloaded cache");
        assert_eq!(reloaded_cache.path.comps.len(), 4, "{comp:?}: duplicate span must be dropped");

        let after_err = posting::post_hold(&reloaded, false)
            .expect_err("reloaded operation with duplicate comp span must not post");
        assert!(
            after_err.contains("Contour1"),
            "{comp:?}: refusal must name the operation: {after_err}"
        );
        assert!(
            posting::stream_records(&reloaded).is_err(),
            "{comp:?}: stream_records must also refuse the stale operation"
        );
    }
}
