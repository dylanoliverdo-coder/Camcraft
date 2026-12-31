//! Tests of the scan of `threads.rs`: partial results, refusals and the
//! record a find becomes (#6374, slice S3). Our own tests.

use std::sync::LazyLock;

use camcraft_kernel::machining_mesh::machining_mesh;
use camcraft_kernel::solidcore_impl::SolidcoreKernel;
use camcraft_kernel::solidcore_step::import_step_model_assuming;

use super::*;

/// The public plate model, read and meshed by the kernel.
fn plate() -> (StepModel, Vec<(String, MachiningMesh)>) {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/models/plate/interface_plate_y.step");
    let data = std::fs::read(path).expect("the plate model");
    let stop = CancelToken::new();
    let import = import_step_model_assuming(&mut SolidcoreKernel::default(), &data, &stop, None).expect("the kernel reads it");
    let meshes = import.solids.iter().map(|s| ("solid #1".to_owned(), machining_mesh(s, 0.02, &stop).expect("the kernel meshes it"))).collect();
    (import, meshes)
}

/// The mesh of the plate, made once: a record reads it only, and the import in
/// a debug build takes seconds.
static PLATE_MESH: LazyLock<MachiningMesh> = LazyLock::new(|| plate().1.swap_remove(0).1);

fn two_plates() -> (StepModel, Vec<(String, MachiningMesh)>) {
    let (mut first, mut meshes) = plate();
    let (mut second, mut second_meshes) = plate();
    first.solids.append(&mut second.solids);
    second_meshes[0].0 = "solid #2".to_owned();
    meshes.append(&mut second_meshes);
    (first, meshes)
}

/// A clean open through thread find (the plug's own clean case).
fn clean_find() -> ThreadFind {
    super::tests::clean()
}

/// The record of a find, as `found` writes it (one solid, offset 0).
fn record(f: &ThreadFind) -> FoundThread {
    found(0, 0, f, &PLATE_MESH)
}

#[test]
fn the_hand_of_the_helix_reaches_the_record() {
    let right = record(&clean_find());
    assert_eq!(right.hand, Some(ScanHand::Right));
    let mut f = clean_find();
    if let Some(h) = f.helix.as_mut() {
        h.hand = Hand::Left;
    }
    assert_eq!(record(&f).hand, Some(ScanHand::Left));
    f.helix = None;
    assert_eq!(record(&f).hand, None);
}

#[test]
fn each_end_and_cause_has_its_own_name_in_the_record() {
    use EndKind::*;
    let ends = [Open, Chamfer, Bore, StepToBore, DrillPoint, Floor, General, Missing];
    let names = ["open", "chamfer", "bore", "step to bore", "drill point", "floor", "general face", "missing"];
    for (e, name) in ends.into_iter().zip(names) {
        let mut f = clean_find();
        f.ends = [e, Open];
        assert_eq!(record(&f).ends, [name.to_owned(), "open".to_owned()], "{e:?} first");
        f.ends = [Open, e];
        assert_eq!(record(&f).ends, ["open".to_owned(), name.to_owned()], "{e:?} second");
    }
    use ThreadCause::*;
    let causes = [Tapered, FlankAngle, MultiStart, Partial, PitchNotConstant, NotFullCircle, EndNotBuildable, ProfileUnread];
    let names = ["tapered", "flank angle", "multi-start", "partial", "pitch not constant", "not full circle", "end not buildable", "profile unread"];
    for (c, name) in causes.into_iter().zip(names) {
        let mut f = clean_find();
        f.causes = vec![c];
        assert_eq!(record(&f).causes, vec![name.to_owned()], "{c:?}");
    }
}

fn not_checked(scan: &ThreadScan) -> &str {
    match &scan.state {
        ScanState::NotChecked(why) => why,
        ScanState::Complete => panic!("expected a scan that did not run to its end: {scan:?}"),
    }
}

#[test]
fn the_plate_scan_is_complete_with_the_two_threads() {
    let (import, meshes) = plate();
    let scan = scan(&import, &meshes, DetectLimits::default(), &CancelToken::new());
    assert_eq!(scan.state, ScanState::Complete);
    assert_eq!(scan.finds.len(), 2);
}

#[test]
fn a_cancelled_scan_says_so_and_never_reads_as_no_threads() {
    let (import, meshes) = two_plates();
    let stop = CancelToken::new();
    stop.cancel();
    let scan = scan(&import, &meshes, DetectLimits::default(), &stop);
    assert_eq!(not_checked(&scan), "solid #1: the scan was cancelled");
    assert!(scan.finds.is_empty());
}

#[test]
fn an_open_mesh_is_not_checked_and_earlier_finds_are_kept() {
    let (import, mut meshes) = two_plates();
    meshes[1].1.triangles.pop();
    meshes[1].1.tri_face.pop();
    let scan = scan(&import, &meshes, DetectLimits::default(), &CancelToken::new());
    let why = not_checked(&scan);
    assert!(why.starts_with("solid #2: the mesh is open"), "{why}");
    assert_eq!(scan.finds.len(), 2);
    assert!(scan.finds.iter().all(|find| find.solid == 0));
}

#[test]
fn a_scan_over_the_face_budget_is_not_checked() {
    let (import, meshes) = plate();
    let limits = DetectLimits { max_fit_faces: 0 };
    let scan = scan(&import, &meshes, limits, &CancelToken::new());
    let why = not_checked(&scan);
    assert!(why.ends_with("faces would enter the helix fit, over the budget of 0"), "{why}");
    assert!(scan.finds.is_empty());
}

#[test]
fn a_mesh_that_the_detector_refuses_is_named_and_never_refuses_the_import() {
    let (import, mut meshes) = plate();
    meshes[0].1.tri_face.pop();
    let scan = scan(&import, &meshes, DetectLimits::default(), &CancelToken::new());
    let why = not_checked(&scan);
    assert!(why.starts_with("solid #1: the detector refused the mesh"), "{why}");
    assert!(scan.finds.is_empty());
}

#[test]
fn the_unit_that_was_assumed_is_kept_with_the_scan() {
    let (mut import, meshes) = plate();
    import.assumed_mm = Some(25.4);
    let scan = scan(&import, &meshes, DetectLimits::default(), &CancelToken::new());
    assert_eq!(scan.assumed_mm, Some(25.4));
}
