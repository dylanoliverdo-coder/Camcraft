//! Provenance: regression from our SolidCraft plate fixture reported in #3444.
//! Gate map (M12.1): covers camcraft_kernel::{machining_mesh, mesh_fallback}.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use camcraft_kernel::machining_mesh::{MeshRefusal, machining_mesh};
use camcraft_kernel::mesh_fallback::constrained_mesher_runs;
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::import_step;
use solidcore::kernel::CancelToken;

/// The constrained mesher's turn is one per process (#5955), and every
/// plate test here takes it. Each test holds this lock, and starts once no
/// run (one a cancel abandoned included) is alive, so the cancel pins meet
/// their own run, never the wait for another test's.
static PLATE: Mutex<()> = Mutex::new(());

fn alone() -> MutexGuard<'static, ()> {
    let held = PLATE.lock().unwrap_or_else(PoisonError::into_inner);
    let since = Instant::now();
    while constrained_mesher_runs() > 0 {
        assert!(since.elapsed() < Duration::from_secs(120), "an abandoned constrained-mesher run did not end");
        std::thread::sleep(Duration::from_millis(5));
    }
    held
}

#[test]
fn hole_on_pocket_wall_meshes_within_tolerance() {
    let _alone = alone();
    let bytes = include_bytes!("../../../testdata/models/hole_on_pocket_wall.step");
    let mut kernel = SolidcoreKernel::default();
    let mut imported = import_step(&mut kernel, bytes, &CancelToken::new())
        .expect("the hole on the pocket wall must import");
    assert_eq!(imported.solids.len(), 1, "the plate has one solid");
    let solid = imported.solids.remove(0);
    let mesh = machining_mesh(&solid, 0.005, &CancelToken::new())
        .expect("the hole on the pocket wall must mesh within 0.005 mm");
    assert_eq!(mesh.report.open_sides, 0);
    assert!(mesh.report.deviation.largest() <= 0.005, "{:?}", mesh.report.deviation);
    assert_eq!(mesh.report.faces, 13);
    assert!(mesh.report.volume > 0.0);
    let expected_volume = 140_000.0 - 117.0 * std::f64::consts::PI;
    assert!((mesh.report.volume - expected_volume).abs() < 1.0, "{:?}", mesh.report);
}

#[test]
fn hole_on_pocket_wall_solidcraft_meshes_within_tolerance() {
    let _alone = alone();
    let bytes = include_bytes!("../../../testdata/models/hole_on_pocket_wall.sc");
    let imported = camcraft_kernel::solidcraft::import_solidcraft(
        &mut SolidcoreKernel::default(),
        bytes,
        &CancelToken::new(),
    )
    .expect("the hole on the pocket wall must import from Solidcraft");
    let mesh = machining_mesh(&imported.solid, 0.005, &CancelToken::new())
        .expect("the Solidcraft hole on the pocket wall must mesh within 0.005 mm");
    assert_eq!(mesh.report.open_sides, 0);
    assert!(mesh.report.deviation.largest() <= 0.005, "{:?}", mesh.report.deviation);
    assert_eq!(mesh.report.faces, 13);
    assert!(mesh.report.volume > 0.0);
    let expected_volume = 140_000.0 - 117.0 * std::f64::consts::PI;
    assert!((mesh.report.volume - expected_volume).abs() < 1.0, "{:?}", mesh.report);
}

/// The plate at 0.005 mm: the display planner caps a face of it, so the
/// constrained mesher replaces the display plan (#3444).
fn plate() -> camcraft_kernel::solidcore_step::StepSolid {
    let bytes = include_bytes!("../../../testdata/models/hole_on_pocket_wall.step");
    let mut imported = import_step(&mut SolidcoreKernel::default(), bytes, &CancelToken::new())
        .expect("the hole on the pocket wall must import");
    imported.solids.remove(0)
}

/// #3512: a cancel while the constrained mesher runs stops the mesh at
/// once with a refusal that names the fallback; no plan of it is used.
/// The token turns cancelled at its 4th poll: before planning, before the
/// fallback, and once as the wait starts come first, so the cancel falls
/// one 20 ms poll into the fallback. That needs the fallback to run longer
/// than one poll; on this plate it runs about 1.2 s in debug. [`alone`]
/// keeps the turn free, so the cancel meets the run, not the wait.
#[test]
fn a_cancel_stops_the_constrained_mesher_while_it_runs() {
    let _alone = alone();
    let solid = plate();
    let stop = CancelToken::after_polls(4);
    let started = Instant::now();
    let res = machining_mesh(&solid, 0.005, &stop);
    let took = started.elapsed();
    assert!(
        matches!(res, Err(MeshRefusal::TimedOut("the constrained mesher"))),
        "the cancel must stop the fallback where it runs, got {res:?} after {took:?}"
    );
    // "At once", without a clock: the refusal comes while the mesher it
    // stopped waiting for still runs.
    assert!(
        constrained_mesher_runs() >= 1,
        "the cancel waited for the constrained mesher to end ({took:?})"
    );
}

/// #3511: the mesh says which face the constrained mesher replaced the
/// display plan for, and what the display plan had reached there.
#[test]
fn the_mesh_says_which_face_the_constrained_mesher_replaced() {
    let _alone = alone();
    let mesh = machining_mesh(&plate(), 0.005, &CancelToken::new()).expect("the plate meshes within 0.005 mm");
    let said: Vec<&String> = mesh.report.notes.iter().filter(|n| n.contains("the constrained mesher replaced the display plan")).collect();
    assert_eq!(said.len(), 1, "one note names the capped face: {:?}", mesh.report.notes);
    assert!(said[0].starts_with("face 12: the display planner capped it at "), "{}", said[0]);
}

/// #5955 with #3512: a run of the constrained mesher that a cancel
/// abandoned still counts, so the next fallback waits for it and never runs
/// beside it. One import worker at most, abandoned runs included.
#[test]
fn a_fallback_waits_for_the_run_a_cancel_abandoned() {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    let _alone = alone();
    let solid = plate();
    let abandoned = machining_mesh(&solid, 0.005, &CancelToken::after_polls(4));
    assert!(matches!(abandoned, Err(MeshRefusal::TimedOut("the constrained mesher"))), "{abandoned:?}");
    let done = AtomicBool::new(false);
    let most = AtomicUsize::new(0);
    let mesh = std::thread::scope(|s| {
        s.spawn(|| {
            while !done.load(Ordering::Acquire) {
                most.fetch_max(constrained_mesher_runs(), Ordering::AcqRel);
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        let mesh = machining_mesh(&solid, 0.005, &CancelToken::new());
        done.store(true, Ordering::Release);
        mesh
    });
    let mesh = mesh.expect("the plate meshes once the abandoned run ends");
    assert!(mesh.report.notes.iter().any(|n| n.contains("the constrained mesher replaced the display plan")), "{:?}", mesh.report.notes);
    assert_eq!(most.load(Ordering::Acquire), 1, "the next fallback ran beside the abandoned one");
}
