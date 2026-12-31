//! #4444: a staged generation run with `finish_watched` counts its steps
//! into a shared progress counter while it works. A result marks the
//! counter complete (100 %); a cancel stops the job at its next cancel
//! point with a refusal and no path, and its counter stays below 100 %.
//! The counter only counts: the watched path equals the plain one.
//!
//! Provenance: our own fixtures (pocket_support's block with a pocket).
//!
//! Gate map (#4444): covers app::commands (operation generate),
//! app::operation (run_job), motion::progress, motion::cancel,
//! motion::machining3d (ladder), motion::machining2d (contour, #6956).

mod pocket_support;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, GenerationProgress, History, ImportModel, RegenerateBatch, SetStock, StagedGeneration};
use camcraft_app::links::Links;
use camcraft_app::machining2d::{AdaptiveMethod, PocketStrategy};
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;
use pocket_support::{block_with_pocket, rounded_rect};

const TOOL: &str = "EM-0600-4FL";

/// A 60 x 40 x 20 block with a 34 x 16 pocket to z 14, roughed by a 3D
/// Adaptive "R1" in two 3 mm levels with the 6 mm end mill.
fn job() -> World {
    job_with(3.0)
}

/// The same job with a `stepdown` of its own.
fn job_with(stepdown: f64) -> World {
    let world = new_world();
    let mut h = History::default();
    let part = block_with_pocket(30.0, 20.0, &rounded_rect(17.0, 8.0, 0.0, 1), 14.0, 20.0);
    h.execute(&world, ImportModel::from_mesh("part", part));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 }, Default::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, t).expect("tool"));
    let params = pocket_params(stepdown);
    h.execute(&world, CreateOperation::new(&world, "R1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
    world
}

fn pocket_params(stepdown: f64) -> OpParams {
    OpParams::Pocket3D {
        pass_start: Default::default(),
        links: Links::ROUGH3D,
        stepover: 2.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: Some(Height::fixed(25.0)),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(14.0),
        stepdown,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        strategy: PocketStrategy::Adaptive,
        entry: Entry3D::Helix,
        helix_radius: 1.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell: false,
        method: AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

#[test]
fn a_watched_generation_counts_its_levels_and_ends_complete_with_the_same_path() {
    let world = job();
    let plain = GenerateOperation::new(&world, "R1").expect("generates");
    let progress = Arc::new(GenerationProgress::new());
    let watched = StagedGeneration::new(&world, "R1")
        .expect("stages")
        .finish_watched(Arc::new(AtomicBool::new(false)), Arc::clone(&progress))
        .expect("generates");
    let r = progress.reading();
    assert!(r.complete, "a result marks the counter complete");
    assert_eq!(r.percent, Some(100));
    // The job's two own steps and one per level (two levels at least).
    assert!(r.steps >= 4, "steps counted while it worked: {r:?}");
    assert!(r.total >= 4, "the level count was announced: {r:?}");
    let mut h = History::default();
    h.execute(&world, plain);
    let e = camcraft_app::model::find_by_name(&world, "R1").expect("op");
    let first = camcraft_app::model::toolpath_of(&world, &e).expect("path");
    h.undo(&world);
    h.execute(&world, watched);
    let second = camcraft_app::model::toolpath_of(&world, &e).expect("path");
    assert_eq!(first, second, "a progress report never changes the output");
}

#[test]
fn a_cancelled_generation_refuses_with_no_path_and_never_reads_complete() {
    let world = job();
    let progress = Arc::new(GenerationProgress::new());
    let result = StagedGeneration::new(&world, "R1")
        .expect("stages")
        .finish_watched(Arc::new(AtomicBool::new(true)), Arc::clone(&progress));
    let Err(err) = result else { panic!("a cancelled job must refuse") };
    assert!(err.to_string().contains("cancelled"), "{err}");
    let r = progress.reading();
    assert!(!r.complete, "a cancel is never a complete result");
    assert_eq!(r.steps, 1, "it stopped at its first cancel point: {r:?}");
    // Stopped before the generator announced a count: no percentage at all.
    assert!(r.percent.is_none_or(|p| p < 100), "{r:?}");
}

/// #6955: a cancel that comes while a batch round runs. The job of the
/// round starts with one 3 mm level; the test sets the batch flag once the
/// job counted its first level, so the flag is set during the work. The job
/// stops at its next cancel point with a refusal, its sink never reads
/// complete and counts at most one more step, and the batch lands nothing.
/// The job takes tens of seconds, so no sleep decides the order.
#[test]
fn a_cancel_during_a_batch_round_stops_the_running_job_and_lands_nothing() {
    let world = job_with(20.0);
    let mut h = History::default();
    h.execute(&world, GenerateOperation::new(&world, "R1").expect("one level generates"));
    h.execute(&world, EditOperationParams::new(&world, "R1", pocket_params(3.0)).expect("edit"));
    let before = camcraft_app::model::find_by_name(&world, "R1")
        .and_then(|e| camcraft_app::model::toolpath_of(&world, &e))
        .expect("the old path");
    let mut batch = RegenerateBatch::new(&world);
    let round = batch.next_round(&world).expect("R1 is Stale");
    let sink = Arc::new(GenerationProgress::new());
    let flag = Arc::new(AtomicBool::new(false));
    let worker = {
        let (flag, sink) = (Arc::clone(&flag), Arc::clone(&sink));
        std::thread::spawn(move || round.finish_watched(flag, vec![sink]))
    };
    let end = std::time::Instant::now() + std::time::Duration::from_secs(300);
    while sink.reading().steps <= sink.reading().job {
        assert!(std::time::Instant::now() < end, "the job counted no level in 300 s");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    flag.store(true, std::sync::atomic::Ordering::SeqCst);
    let at_cancel = sink.reading().steps;
    batch.land(worker.join().expect("the round thread"));
    let after = sink.reading();
    assert!(!after.complete, "a cancelled job never reads complete: {after:?}");
    assert!(after.steps <= at_cancel + 1, "no progress after the cancel: {at_cancel} then {after:?}");
    assert_eq!(batch.finish(&world).regenerated(), 0, "the cancelled job lands no path");
    let kept = camcraft_app::model::find_by_name(&world, "R1")
        .and_then(|e| camcraft_app::model::toolpath_of(&world, &e))
        .expect("the old path");
    assert_eq!(kept, before, "the old path stays");
}

/// #6956: the same block, cut round its outline by a 2D Contour "C1" in
/// three 2 mm levels (z 20 to 14).
fn contour_job() -> World {
    let world = job();
    let mut h = History::default();
    let params = OpParams::Contour {
        floor_stock: 0.0,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(30.0),
        retract_z: Height::fixed(25.0),
        top_z: Height::fixed(20.0),
        bottom_z: Height::fixed(14.0),
        stepdown: 2.0,
        feed: 1000.0,
        plunge_feed: 300.0,
        climb: true,
        side: camcraft_app::machining2d::Side::Auto,
        lead: camcraft_app::machining2d::Lead::None,
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 5.0,
        tab_height: 1.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        links: Links::PLANAR,
        chain_overrides: Vec::new(),
        finish: None,
        finish_feed: None,
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "C1", TOOL, SrcRef::Entity("part".into()), params).expect("create"));
    world
}

#[test]
fn a_watched_2d_contour_announces_its_levels_and_cuts_the_same_path() {
    let world = contour_job();
    let plain = GenerateOperation::new(&world, "C1").expect("generates");
    let progress = Arc::new(GenerationProgress::new());
    let watched = StagedGeneration::new(&world, "C1")
        .expect("stages")
        .finish_watched(Arc::new(AtomicBool::new(false)), Arc::clone(&progress))
        .expect("generates");
    let r = progress.reading();
    assert!(r.complete, "a result marks the counter complete");
    assert_eq!(r.percent, Some(100));
    // The generator announced one step per ring of each of its three
    // levels, on top of the job's own two: so the overlay and the
    // Browser row show a percentage while it works (O3 of #4444).
    assert!(r.total.saturating_sub(r.job) >= 3, "the 2D contour announced its levels: {r:?}");
    assert_eq!(r.steps, r.total, "each announced step was counted: {r:?}");
    let mut h = History::default();
    h.execute(&world, plain);
    let e = camcraft_app::model::find_by_name(&world, "C1").expect("op");
    let first = camcraft_app::model::toolpath_of(&world, &e).expect("path");
    h.undo(&world);
    h.execute(&world, watched);
    let second = camcraft_app::model::toolpath_of(&world, &e).expect("path");
    assert_eq!(first, second, "a progress report never changes the 2D output");
}
