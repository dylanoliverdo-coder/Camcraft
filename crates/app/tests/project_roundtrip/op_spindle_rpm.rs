//! #5172: the per-operation spindle speed override saves and loads
//! whole, steps the file above the unconditional version, and leaves a
//! file without an override at its old version.
//! Provenance: our own file format (`project/file.rs`).
//!
//! Gate map: covers app::project (wire, apply, file, validate).

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, History, SetStock};
use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpType, SrcRef, seed_params};
use camcraft_app::project::{self, OP_SPINDLE_RPM_PROJECT_VERSION, PROJECT_VERSION};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn with_face(spindle_rpm: Option<f64>) -> World {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 50.0, dz: 10.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    let params = seed_params(OpType::Face.ordinal());
    h.execute(
        &world,
        CreateOperation::with_spindle_rpm(&world, "F1", "EM-0400-2FL", SrcRef::Stock, params, spindle_rpm, false)
            .expect("create"),
    );
    world
}

fn version(text: &str) -> u64 {
    serde_json::from_str::<serde_json::Value>(text).expect("json")["version"].as_u64().expect("version")
}

fn op_rpm(world: &World) -> Option<f64> {
    let e = model::find_by_name(world, "F1").expect("op");
    model::operation_of(world, &e).expect("operation").spindle_rpm
}

#[test]
fn op_spindle_rpm_round_trips_and_steps_the_version() {
    let world = with_face(Some(5400.0));
    let text = project::save_text(&world).expect("save");
    assert_eq!(version(&text), u64::from(OP_SPINDLE_RPM_PROJECT_VERSION), "override steps the file version");
    let back = new_world();
    project::open(&back, &text).expect("open");
    assert_eq!(op_rpm(&back), Some(5400.0));
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-identical round trip");
}

#[test]
fn an_operation_without_spindle_rpm_keeps_its_version_and_keys() {
    let world = with_face(None);
    let text = project::save_text(&world).expect("save");
    assert_eq!(version(&text), u64::from(PROJECT_VERSION), "no override, no version step");
    assert!(!text.contains("spindle_rpm"), "no spindle_rpm key written when blank: {text}");
    let back = new_world();
    project::open(&back, &text).expect("open");
    assert_eq!(op_rpm(&back), None);
}

#[test]
fn an_older_reader_cannot_read_an_op_spindle_rpm_file() {
    // The step stands above each version that a reader without the key
    // accepts: the unconditional version, the v89, v90 and v91 steps, the
    // v93 retract-feed step of #4719, the v94 step of #1449, the v95
    // coarse_cause step of #4670, the v96 shared geometry step of #5985, the
    // v97 WCS-from-pivot step of #5455 and the v98 floor stock step of
    // #4718, and the v99 document work-offset step of #6132. Such a reader would ignore
    // `spindle_rpm` and post the tool's speed.
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > PROJECT_VERSION) };
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > project::TRUNNION_MOUNT_PROJECT_VERSION) };
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > project::CONTOUR_FINISH_PROJECT_VERSION) };
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > project::MODEL_GROUP_PROJECT_VERSION) };
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > project::RETRACT_FEED_PROJECT_VERSION) };
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > project::PREDRILLED_ONLY_PROJECT_VERSION) };
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > project::COARSE_CAUSE_PROJECT_VERSION) };
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > project::SHARED_GEOMETRY_PROJECT_VERSION) };
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > project::WCS_FROM_PIVOT_PROJECT_VERSION) };
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > project::FLOOR_STOCK_PROJECT_VERSION) };
    const { assert!(OP_SPINDLE_RPM_PROJECT_VERSION > project::DOC_WORK_OFFSET_PROJECT_VERSION) };
    const { assert!(project::NEWEST_PROJECT_VERSION >= OP_SPINDLE_RPM_PROJECT_VERSION) };
    // The number on disk: 101, the step above #6509's 100.
    assert_eq!(OP_SPINDLE_RPM_PROJECT_VERSION, 101);
    let world = with_face(Some(4200.0));
    let text = project::save_text(&world).expect("save");
    assert_eq!(version(&text), 101, "a file with an override never says a version that an older reader accepts");
    let mut doc: serde_json::Value = serde_json::from_str(&text).expect("json");
    let future = project::NEWEST_PROJECT_VERSION + 1;
    doc["version"] = future.into();
    match project::open(&new_world(), &doc.to_string()) {
        Err(project::ProjectError::UnsupportedVersion(v)) if v == future => {}
        other => panic!("expected UnsupportedVersion({future}), got {other:?}"),
    }
}

/// #4718 and #5172: a Pocket with floor stock (v98) and an override says
/// v101, reads both back byte-identically, and says v98 again when the
/// override is cleared.
#[test]
fn floor_stock_and_an_override_save_as_v101_and_clearing_the_override_returns_to_v98() {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    let mut params = seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { floor_stock, .. } = &mut params {
        *floor_stock = 0.5;
    }
    let create = CreateOperation::with_spindle_rpm(&world, "F1", "EM-0400-2FL", SrcRef::Stock, params, Some(4800.0), false);
    h.execute(&world, create.expect("create"));
    let text = project::save_text(&world).expect("save");
    assert_eq!(version(&text), u64::from(OP_SPINDLE_RPM_PROJECT_VERSION), "the override steps above floor stock");
    let back = new_world();
    project::open(&back, &text).expect("open");
    assert_eq!(op_rpm(&back), Some(4800.0));
    let e = model::find_by_name(&back, "F1").expect("op");
    assert_eq!(model::operation_of(&back, &e).expect("operation").params.floor_stock(), Some(0.5));
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-identical round trip");
    h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "F1", None).expect("clear"));
    let cleared = project::save_text(&world).expect("save cleared");
    assert_eq!(version(&cleared), u64::from(project::FLOOR_STOCK_PROJECT_VERSION), "floor stock alone is v98");
}

/// #6132 and #5172: a document work offset (v99) and an override say v101,
/// read both back byte-identically, and say v99 again when the override is
/// cleared. The v99 file still loads in this build.
#[test]
fn a_document_work_offset_and_an_override_save_as_v101_and_clearing_the_override_returns_to_v99() {
    let world = with_face(Some(5000.0));
    camcraft_app::setup::set_document_work_offset(&world, Some(1));
    let text = project::save_text(&world).expect("save");
    assert_eq!(version(&text), u64::from(OP_SPINDLE_RPM_PROJECT_VERSION), "the override steps above v99");
    let back = new_world();
    project::open(&back, &text).expect("open v101");
    assert_eq!(op_rpm(&back), Some(5000.0));
    assert_eq!(camcraft_app::setup::document_work_offset(&back), Some(1));
    assert_eq!(project::save_text(&back).expect("save again"), text, "byte-identical round trip");
    let mut h = History::default();
    h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "F1", None).expect("clear"));
    let cleared = project::save_text(&world).expect("save cleared");
    assert_eq!(version(&cleared), u64::from(project::DOC_WORK_OFFSET_PROJECT_VERSION), "the work offset alone is v99");
    let v99 = new_world();
    project::open(&v99, &cleared).expect("open v99");
    assert_eq!(camcraft_app::setup::document_work_offset(&v99), Some(1));
}

/// v92 was the number of this step before #4719 took v93 and #1449 took
/// v94. No release wrote it, and this build does not read it: a v92 file
/// is refused by its version, with the override or without.
#[test]
fn a_v92_file_is_refused_by_its_version_with_or_without_the_override() {
    for rpm in [Some(4200.0), None] {
        let text = project::save_text(&with_face(rpm)).expect("save");
        let mut doc: serde_json::Value = serde_json::from_str(&text).expect("json");
        doc["version"] = 92.into();
        match project::open(&new_world(), &doc.to_string()) {
            Err(project::ProjectError::UnsupportedVersion(92)) => {}
            other => panic!("expected UnsupportedVersion(92), got {other:?}"),
        }
    }
}

#[test]
fn a_downgraded_op_spindle_rpm_file_keeps_its_override_and_restores_the_barrier() {
    let world = with_face(Some(6100.0));
    let text = project::save_text(&world).expect("save");
    assert!(version(&text) > u64::from(PROJECT_VERSION));
    let mut doc: serde_json::Value = serde_json::from_str(&text).expect("json");
    doc["version"] = PROJECT_VERSION.into();
    let back = new_world();
    project::open(&back, &doc.to_string()).expect("current reader keeps spindle_rpm");
    assert_eq!(op_rpm(&back), Some(6100.0));
    let saved = project::save_text(&back).expect("save restored");
    assert!(version(&saved) > u64::from(PROJECT_VERSION), "spindle_rpm restores the barrier");
}

#[test]
fn corrupt_op_spindle_rpm_is_refused() {
    let world = with_face(Some(5400.0));
    let text = project::save_text(&world).expect("save");
    let bad = text.replace("5400.0", "-50.0");
    assert!(
        matches!(project::open(&new_world(), &bad), Err(project::ProjectError::Corrupt(_))),
        "negative spindle_rpm must be refused as Corrupt"
    );
    let mut h = History::default();
    let e = model::find_by_name(&world, "F1").expect("op");
    let op = model::operation_of(&world, &e).expect("operation");
    assert!(matches!(op.params, OpParams::Face { .. }));
    h.execute(&world, EditOperationParams::with_spindle_rpm(&world, "F1", None).expect("clear"));
    assert_eq!(op_rpm(&world), None);
}

/// A tapping cycle feeds at the tool's pitch x rpm: a file whose tapping
/// operation carries `spindle_rpm` (no command writes one) is refused at
/// load by name. The same file without the key loads.
#[test]
fn project_load_refuses_spindle_rpm_on_a_tapping_operation() {
    let world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 50.0, dz: 10.0 }, Location::default());
    h.execute(&world, stock.expect("stock"));
    let tap = catalog().into_iter().find(|(n, _)| *n == "TAP-M6").map(|(_, t)| t).expect("tap");
    h.execute(&world, AddTool::new(&world, "TAP-M6", tap).expect("tap tool"));
    let params = seed_params(OpType::Drill.ordinal());
    assert!(matches!(params, OpParams::Drill { cycle: camcraft_app::drilling::CycleChoice::Auto, .. }), "the seed is the Auto cycle");
    h.execute(&world, CreateOperation::new(&world, "Tap1", "TAP-M6", SrcRef::Stock, params).expect("tap op"));
    let text = project::save_text(&world).expect("save");
    project::open(&new_world(), &text).expect("a tap without an override loads");

    let mut doc: serde_json::Value = serde_json::from_str(&text).expect("json");
    doc["version"] = OP_SPINDLE_RPM_PROJECT_VERSION.into();
    let mut patched = false;
    for e in doc["entities"].as_array_mut().expect("entities") {
        if e.get("kind").and_then(|k| k.as_str()) == Some("operation") {
            e["operation"]["spindle_rpm"] = 1800.0.into();
            patched = true;
        }
    }
    assert!(patched, "the tap operation must be in the saved json");
    match project::open(&new_world(), &doc.to_string()) {
        Err(project::ProjectError::Corrupt(why)) => {
            assert!(why.contains("Tap1") && why.contains("a tapping cycle feeds at the tool's pitch x rpm"), "{why}");
        }
        other => panic!("a tap with spindle_rpm must be refused as Corrupt, got {:?}", other.map(|_| ())),
    }
}

#[test]
fn project_load_refuses_spindle_rpm_on_non_spindle_op_or_tool() {
    // 1. A Probe operation mounts a tool (`mounts_tool() == true`), yet its
    // tool kinds turn no spindle -> project load must refuse `spindle_rpm`.
    let probe_world = new_world();
    let mut h = History::default();
    let stock = SetStock::new(&probe_world, StockShape::Box { dx: 60.0, dy: 50.0, dz: 10.0 }, Location::default());
    h.execute(&probe_world, stock.expect("stock"));
    let probe = catalog().into_iter().find(|(n, _)| *n == "PRB-0400").map(|(_, t)| t).expect("probe");
    h.execute(&probe_world, AddTool::new(&probe_world, "PRB-0400", probe).expect("probe tool"));
    let probe_params = seed_params(OpType::Probe.ordinal());
    h.execute(
        &probe_world,
        CreateOperation::new(&probe_world, "P1", "PRB-0400", SrcRef::Stock, probe_params).expect("probe op"),
    );
    let text = project::save_text(&probe_world).expect("save probe");
    let mut doc: serde_json::Value = serde_json::from_str(&text).expect("json");
    doc["version"] = OP_SPINDLE_RPM_PROJECT_VERSION.into();
    let mut patched_op = false;
    for e in doc["entities"].as_array_mut().expect("entities") {
        if e.get("kind").and_then(|k| k.as_str()) == Some("operation") {
            e["operation"]["spindle_rpm"] = 1200.0.into();
            patched_op = true;
        }
    }
    assert!(patched_op, "probe operation entity must exist in saved json");
    assert!(
        matches!(project::open(&new_world(), &doc.to_string()), Err(project::ProjectError::Corrupt(_))),
        "Probe op with spindle_rpm in project file must be refused as Corrupt"
    );

    // 2. Even on a milling op kind, referencing a non-spindle tool (PRB-0400)
    // with `spindle_rpm` set must be refused as Corrupt.
    let mill_world = with_face(Some(5400.0));
    let mill_text = project::save_text(&mill_world).expect("save mill");
    let mut mill_doc: serde_json::Value = serde_json::from_str(&mill_text).expect("json");
    let mut patched_tool = false;
    for e in mill_doc["entities"].as_array_mut().expect("entities") {
        if e.get("kind").and_then(|k| k.as_str()) == Some("tool") {
            e["tool"]["kind"] = "probe".into();
            patched_tool = true;
        }
    }
    assert!(patched_tool, "tool entity must exist in saved json");
    assert!(
        matches!(project::open(&new_world(), &mill_doc.to_string()), Err(project::ProjectError::Corrupt(_))),
        "operation with spindle_rpm and non-spindle tool in project file must be refused as Corrupt"
    );
}
