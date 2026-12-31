//! #6387 slice 3: a path whose only moved input is the program ahead
//! reads "check to rerun" (`EditState::RerunCheck`), and every other move
//! reads "regenerate". The post refuses both. A reopened project that this
//! thread never saw reads the stricter "regenerate".
//! Provenance: our own synthetic boxes; no vendor material.

use camcraft_app::commands::{
    AddTool, CreateOperation, EditOperationLinks, EditOperationParams, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{self, EditState, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::posting;
use camcraft_app::project;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

const TOOL: &str = "EM-0400-2FL";
const SECOND_TOOL: &str = "Second tool";
const ROUGH: &str = "Rough";
const FINISH: &str = "Finish";

fn top_of(world: &World, body: &str) -> GeoSel {
    let entity = model::find_by_name(world, body).expect("body");
    let features = model::features_of(world, &entity).expect("body features");
    let top = features.faces.iter().find(|face| face.normal[2] > 0.99).expect("top face");
    GeoSel { entity: body.into(), feature: FeatureSel::Face(top.id) }
}

fn face_params(depth: f64) -> OpParams {
    let mut params = operation::seed_params(OpType::Face.ordinal());
    let OpParams::Face { clearance_z, cut_z, .. } = &mut params else {
        panic!("Face seed");
    };
    *clearance_z = Height::fixed(30.0);
    *cut_z = Height::fixed(depth);
    params
}

/// A rough Face on body "a" and a finish Face on body "b", both generated.
fn program() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 }, Location::default()).expect("stock"));
    let (_, tool) = catalog().into_iter().find(|(name, _)| *name == TOOL).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool.clone()).expect("tool"));
    h.execute(&world, AddTool::new(&world, SECOND_TOOL, tool).expect("second tool"));
    for body in ["a", "b"] {
        h.execute(&world, ImportModel::from_mesh(body, cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 8.0))));
    }
    for (name, body, depth) in [(ROUGH, "a", 9.0), (FINISH, "b", 7.0)] {
        let src = SrcRef::Selection(vec![top_of(&world, body)]);
        h.execute(&world, CreateOperation::new(&world, name, TOOL, src, face_params(depth)).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate"));
    }
    (world, h)
}

fn state(world: &World, name: &str) -> EditState {
    operation::edit_state_of(world, &model::find_by_name(world, name).expect("op"))
}

/// The state of `name`, checked against the post: a blocking state means
/// the post refuses the program (it names the first stale operation, which
/// need not be `name`), and a current state leaves no refusal that names it.
fn checked(world: &World, name: &str, step: &str) -> EditState {
    let st = state(world, name);
    let refusal = posting::program_ops(world).err().unwrap_or_default();
    if st.blocks_post() {
        assert!(!refusal.is_empty(), "{step}: {name} is {st:?}, the post lets the program pass");
    } else {
        assert!(!refusal.contains(name), "{step}: {name} is current, the post says {refusal:?}");
    }
    st
}

/// Change the depth of the rough Face: its own stamp is dropped.
fn rough_edit(world: &World, h: &mut History) {
    h.execute(world, EditOperationParams::new(world, ROUGH, face_params(8.5)).expect("edit rough"));
}

#[test]
fn only_a_new_path_ahead_reads_check_to_rerun_and_the_post_refuses_it() {
    let (world, mut h) = program();
    assert_eq!(checked(&world, FINISH, "generated"), EditState::Current);

    rough_edit(&world, &mut h);
    assert_eq!(checked(&world, ROUGH, "rough edited"), EditState::Regenerate, "an own edit is a path to regenerate");
    assert_eq!(checked(&world, FINISH, "rough edited, not generated"), EditState::Current, "no new path ahead yet");

    h.execute(&world, GenerateOperation::new(&world, ROUGH).expect("generate rough"));
    assert_eq!(checked(&world, ROUGH, "rough generated"), EditState::Current);
    let st = checked(&world, FINISH, "rough has a new path");
    assert_eq!(st, EditState::RerunCheck);
    assert!(st.blocks_post());
    let why = posting::program_ops(&world).expect_err("the post refuses");
    assert!(why.contains(FINISH) && why.contains("regenerate before posting"), "{why}");

    h.execute(&world, GenerateOperation::new(&world, FINISH).expect("generate finish"));
    assert_eq!(checked(&world, FINISH, "finish generated"), EditState::Current);
}

#[test]
fn undo_and_redo_keep_the_check_state_and_never_read_current() {
    let (world, mut h) = program();
    rough_edit(&world, &mut h);
    h.execute(&world, GenerateOperation::new(&world, ROUGH).expect("generate rough"));
    h.execute(&world, GenerateOperation::new(&world, FINISH).expect("generate finish"));
    assert_eq!(checked(&world, FINISH, "all generated"), EditState::Current);

    assert!(h.undo(&world), "undo the finish generation");
    assert_eq!(checked(&world, FINISH, "finish generation undone"), EditState::RerunCheck);
    assert!(h.redo(&world), "redo the finish generation");
    assert_eq!(checked(&world, FINISH, "finish generation redone"), EditState::Current);

    assert!(h.undo(&world) && h.undo(&world), "undo finish and rough generation");
    assert_eq!(checked(&world, ROUGH, "rough generation undone"), EditState::Regenerate);
    assert!(h.undo(&world), "undo the rough edit");
    assert_eq!(checked(&world, ROUGH, "rough edit undone"), EditState::Current);
    assert_eq!(checked(&world, FINISH, "all undone"), EditState::Current);
}

#[test]
fn another_moved_input_reads_regenerate_not_check_to_rerun() {
    let (world, mut h) = program();
    rough_edit(&world, &mut h);
    h.execute(&world, GenerateOperation::new(&world, ROUGH).expect("generate rough"));
    assert_eq!(checked(&world, FINISH, "program ahead moved"), EditState::RerunCheck);

    // The own tool moves as well: more than the program ahead moved.
    h.execute(&world, EditOperationLinks::new(&world, FINISH, Some(SECOND_TOOL), None).expect("change tool"));
    assert_eq!(checked(&world, FINISH, "program ahead and tool moved"), EditState::Regenerate);
    assert!(h.undo(&world), "undo the tool change");
    assert_eq!(checked(&world, FINISH, "tool change undone"), EditState::RerunCheck);

    // The own parameters move as well.
    h.execute(&world, EditOperationParams::new(&world, FINISH, face_params(6.5)).expect("edit finish"));
    assert_eq!(checked(&world, FINISH, "program ahead and own depth moved"), EditState::Regenerate);
    assert!(h.undo(&world), "undo the finish edit");

    // The stock moves as well.
    let taller = StockShape::Box { dx: 20.0, dy: 20.0, dz: 12.0 };
    h.execute(&world, SetStock::new(&world, taller, Location::default()).expect("taller stock"));
    assert_eq!(checked(&world, FINISH, "program ahead and stock moved"), EditState::Regenerate);
}

#[test]
fn a_reopened_project_reads_check_to_rerun_only_where_the_proof_exists() {
    let (world, mut h) = program();
    rough_edit(&world, &mut h);
    h.execute(&world, GenerateOperation::new(&world, ROUGH).expect("generate rough"));
    assert_eq!(checked(&world, FINISH, "before saving"), EditState::RerunCheck);
    let path = std::env::temp_dir().join(format!("camcraft-6387-rerun-{}.camproj", std::process::id()));
    project::save(&world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read back");
    let _ = std::fs::remove_file(&path);

    // Same thread: the stored stamp was seen, and the recomputation proves it.
    let same = new_world();
    project::open(&same, &text).expect("reopen");
    assert_eq!(checked(&same, FINISH, "reopened on the same thread"), EditState::RerunCheck);

    // A fresh thread has no memory of the stamp: the stricter word.
    let cold = std::thread::spawn(move || {
        let fresh = new_world();
        project::open(&fresh, &text).expect("reopen");
        let st = checked(&fresh, FINISH, "reopened on a cold thread");
        let rough = checked(&fresh, ROUGH, "reopened on a cold thread");
        (st, rough)
    })
    .join()
    .expect("cold thread");
    assert_eq!(cold, (EditState::Regenerate, EditState::Current));
}
