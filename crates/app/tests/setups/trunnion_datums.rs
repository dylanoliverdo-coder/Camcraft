//! PR #5007: each work-offset register has one resolved trunnion datum.
//! Provenance: the review reproduction and the setup datum-transfer contract.

use super::{
    CreateSetup, History, SetSetupTrunnion, WorkDatum, World, box_stock, create_face, job, machine,
    posting, run, setup_trunnion, trunnion,
};

/// Keep the rotary line at the WCS origin so the index-swing law cannot
/// hide a disagreement between work datums on upright face operations.
fn datum_job() -> (World, History) {
    let (world, history) = job();
    let mut m = trunnion();
    for axis in &mut m.axes {
        if axis.name == "A" {
            axis.pivot = Some([0.0; 3]);
            axis.nose_to_axis = Some(200.0);
        } else if axis.name == "C" {
            axis.offset = Some([0.0; 3]);
        } else if axis.name == "Z" {
            axis.travel = Some((-200.0, 200.0));
        }
    }
    machine::set(&world, "datum.mch", Some(&m));
    let mut history = history;
    on_pivot(&world, &mut history, "Setup1");
    (world, history)
}

/// #5455: the setup states its WCS origin on the rotary line.
fn on_pivot(world: &World, history: &mut History, setup: &str) {
    let state = camcraft_app::commands::SetSetupWcsFromPivot::new(world, setup, Some([0.0; 3]));
    run(world, history, state, "WCS origin on the pivot");
}

fn second_face(world: &World, history: &mut History, transfer: bool) {
    run(
        world,
        history,
        CreateSetup::new(world, None, transfer.then_some("Setup1")),
        "second setup",
    );
    on_pivot(world, history, "Setup2");
    if !transfer {
        box_stock(world, history, 60.0, 60.0, 20.0);
    }
    create_face(world, history, "Face2", 19.5);
}

fn assert_datum_refusal(why: &str) {
    assert!(
        why.contains("Setup1")
            && why.contains("Setup2")
            && why.contains("G54")
            && why.contains("different trunnion work datums"),
        "{why}"
    );
}

#[test]
fn one_offset_refuses_different_resolved_trunnion_datums() {
    let (world, mut history) = datum_job();
    run(
        &world,
        &mut history,
        SetSetupTrunnion::new(
            &world,
            "Setup1",
            None,
            Some(WorkDatum::Machine([0.0, 0.0, -50.0])),
        ),
        "shift Setup1 datum",
    );
    second_face(&world, &mut history, false);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("unsafe.nc");
    let cps = include_str!("../../../../assets/posts/mach4.cps");
    let why = posting::post_script(&world, &path, cps).expect_err("one G54 cannot hold two datums");
    assert_datum_refusal(&why);
    assert!(!path.exists(), "the refusal writes no program");
}

#[test]
fn one_mount_file_refuses_different_resolved_trunnion_datums() {
    let (world, mut history) = datum_job();
    run(
        &world,
        &mut history,
        SetSetupTrunnion::new(
            &world,
            "Setup1",
            None,
            Some(WorkDatum::Machine([0.0, 0.0, -50.0])),
        ),
        "shift Setup1 datum",
    );
    second_face(&world, &mut history, false);
    run(
        &world,
        &mut history,
        CreateSetup::new(&world, None, Some("Setup2")),
        "third setup",
    );
    let m = machine::of(&world).1.expect("machine");
    run(
        &world,
        &mut history,
        camcraft_app::commands::SetSetupMachine::new(
            &world,
            "Setup3",
            Some(("other.mch".into(), Some(m))),
        ),
        "a separate mount",
    );
    create_face(&world, &mut history, "Face3", 19.5);
    let dir = tempfile::tempdir().expect("temp dir");
    let cps = include_str!("../../../../assets/posts/mach4.cps");
    let why = posting::post_mounts_script(&world, &dir.path().join("unsafe.nc"), cps)
        .expect_err("the first mount still has just one G54 register");
    assert_datum_refusal(&why);
    assert_eq!(
        std::fs::read_dir(dir.path()).expect("directory").count(),
        0,
        "no mount file is written"
    );
}

#[test]
fn a_transferred_trunnion_datum_posts_both_setups_on_one_offset() {
    let (world, mut history) = datum_job();
    let datum = WorkDatum::Machine([0.0, 0.0, -50.0]);
    run(
        &world,
        &mut history,
        SetSetupTrunnion::new(&world, "Setup1", None, Some(datum)),
        "shift datum",
    );
    second_face(&world, &mut history, true);
    assert_eq!(
        setup_trunnion::stated(&world, Some("Setup2")),
        (None, Some(datum))
    );
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("safe.nc");
    posting::post_script(
        &world,
        &path,
        include_str!("../../../../assets/posts/mach4.cps"),
    )
    .expect("the transferred datum is one G54 zero");
    let nc = std::fs::read_to_string(path).expect("posted program");
    assert!(
        nc.contains("Face1") && nc.contains("Face2"),
        "both setups post"
    );
    assert!(nc.contains("Z69.5"), "both faces use the shifted datum");
    assert!(!nc.contains("Z19.5"), "no face uses the unshifted datum");
}

#[test]
fn different_datum_modes_that_resolve_to_one_zero_still_post() {
    let (world, mut history) = datum_job();
    run(
        &world,
        &mut history,
        SetSetupTrunnion::new(&world, "Setup1", None, Some(WorkDatum::APivot)),
        "pivot datum",
    );
    second_face(&world, &mut history, false);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("same-zero.nc");
    posting::post_script(
        &world,
        &path,
        include_str!("../../../../assets/posts/mach4.cps"),
    )
    .expect("the stated A pivot and the unstated C platter are both the origin");
    run(
        &world,
        &mut history,
        SetSetupTrunnion::new(
            &world,
            "Setup2",
            Some([0.0, 0.0, 25.0]),
            Some(WorkDatum::Machine([0.0, 0.0, 25.0])),
        ),
        "different absolute pivot and datum with the same shift",
    );
    posting::post_script(
        &world,
        &path,
        include_str!("../../../../assets/posts/mach4.cps"),
    )
    .expect("compare the resolved shift, not the absolute machine datum or the mode");
}
