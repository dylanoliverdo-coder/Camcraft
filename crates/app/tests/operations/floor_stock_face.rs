//! #4718: Face needs an explicit Top Z to use a signed floor allowance.
//! Gate map (#4718): covers camcraft_app::commands, camcraft_app::operation,
//! camcraft_app::project and camcraft_app::posting.
//! Provenance: synthetic box stock made by these tests.

use camcraft_app::cl::MoveKind;
use camcraft_app::commands::{
    AddTool, ApplyCutRecipe, ChangeOperationKind, CreateOperation, CreateSetup, DeleteEntity, DeleteOperation,
    EditOperationLinks, EditOperationParams, GenerateOperation, History, ImportModel, SetOperationDoNotTouch,
    SetOperationGeometry, SetOperationSetup, SetStock,
};
use camcraft_app::cut_recipe::CutRecipe;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, OpParams, OpType, SrcRef};
use camcraft_app::schema::{Location, STOCK_NAME};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::{posting, project};
use flecs_ecs::prelude::World;
use std::fmt::Display;

const TOOL: &str = "EM-0400-2FL";
const FACE: &str = "Face";
const TOP_REQUIRED: &str = "Face floor stock requires Top Z";

fn document() -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 20.0, dy: 20.0, dz: 10.0 };
    history.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let (_, tool) = catalog().into_iter().find(|(name, _)| *name == TOOL).expect("catalog tool");
    history.execute(&world, AddTool::new(&world, TOOL, tool).expect("add tool"));
    (world, history)
}

fn face(cut: f64, floor: f64, top: Option<f64>) -> OpParams {
    let mut params = operation::seed_params(OpType::Face.ordinal());
    let OpParams::Face { floor_stock, clearance_z, cut_z, top_z, stepdown, .. } = &mut params else {
        panic!("Face seed");
    };
    *floor_stock = floor;
    *clearance_z = Height::fixed(30.0);
    *cut_z = Height::fixed(cut);
    *top_z = top.map(Height::fixed);
    *stepdown = top.map(|_| 2.0);
    params
}

fn assert_top_refusal<T>(result: Result<T, impl Display>, route: &str) {
    let text = result.err().map_or_else(String::new, |error| error.to_string());
    assert!(text.contains(TOP_REQUIRED), "{route}: expected a named Top Z refusal, got {text:?}");
}

#[test]
fn unstaged_face_floor_stock_requires_top_on_create() {
    let (world, _) = document();
    for floor in [0.5, -0.5] {
        let create = CreateOperation::new(&world, FACE, TOOL, SrcRef::Stock, face(4.0, floor, None));
        assert_top_refusal(create, "create");
    }
    assert!(model::find_by_name(&world, FACE).is_none());
}

#[test]
fn unstaged_face_floor_stock_requires_top_on_edit() {
    let (world, mut history) = document();
    let plain = face(4.0, 0.0, None);
    let create = CreateOperation::new(&world, FACE, TOOL, SrcRef::Stock, plain.clone()).expect("zero Face");
    history.execute(&world, create);
    let entity = model::find_by_name(&world, FACE).expect("Face");
    let stored = || model::operation_of(&world, &entity).expect("stored Face").params;
    let edit = EditOperationParams::new(&world, FACE, face(4.0, 0.5, None));
    assert_top_refusal(edit, "add an allowance without Top Z");
    assert_eq!(stored(), plain);

    let staged = face(4.0, -0.5, Some(10.0));
    let edit = EditOperationParams::new(&world, FACE, staged.clone()).expect("set Top Z and floor stock together");
    history.execute(&world, edit);
    let edit = EditOperationParams::new(&world, FACE, face(4.0, -0.5, None));
    assert_top_refusal(edit, "clear Top Z with an allowance");
    assert_eq!(stored(), staged);
    assert!(history.undo(&world));
    assert_eq!(stored(), plain);
    assert!(history.redo(&world));
    assert_eq!(stored(), staged);
}

#[test]
fn either_sign_of_zero_keeps_unstaged_face_path_and_stamp() {
    let (world, mut history) = document();
    let mut baseline = None;
    for floor in [0.0, -0.0] {
        let params = face(4.0, floor, None);
        if model::find_by_name(&world, FACE).is_some() {
            let edit = EditOperationParams::new(&world, FACE, params).expect("edit unstaged zero Face");
            history.execute(&world, edit);
        } else {
            let create = CreateOperation::new(&world, FACE, TOOL, SrcRef::Stock, params).expect("create unstaged zero Face");
            history.execute(&world, create);
        }
        history.execute(&world, GenerateOperation::new(&world, FACE).expect("generate unstaged zero Face"));
        let entity = model::find_by_name(&world, FACE).expect("Face");
        let op = model::operation_of(&world, &entity).expect("stored Face");
        let path = model::toolpath_of(&world, &entity).expect("cached Face").path;
        let passes: Vec<_> = path.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.z == m.to.z).collect();
        assert!(!passes.is_empty(), "Face must cut rows");
        assert!(passes.iter().all(|m| m.to.z == 4.0), "the only cutting level must be nominal Cut Z");
        assert!(op.stamp.is_some());
        let output = (path, op.stamp);
        assert_eq!(*baseline.get_or_insert_with(|| output.clone()), output);
    }
}

#[test]
fn explicit_face_top_keeps_the_existing_stepdown_check() {
    let (world, mut history) = document();
    let mut params = face(4.0, 0.5, Some(10.0));
    let OpParams::Face { stepdown, .. } = &mut params else { panic!("Face seed") };
    *stepdown = None;
    let create = CreateOperation::new(&world, FACE, TOOL, SrcRef::Stock, params).expect("Face with a Top Z");
    history.execute(&world, create);
    let text = GenerateOperation::new(&world, FACE).err().expect("generation requires a stepdown").to_string();
    assert!(text.contains("staged facing needs a positive stepdown"), "{text}");
}

/// Represent a project written before the Top Z guard. The retagged path
/// cuts at 9.5 mm, which is also the old 9 mm nominal cut plus 0.5 mm.
fn open_legacy_unstaged_allowance() -> World {
    let (world, mut history) = document();
    let create = CreateOperation::new(&world, FACE, TOOL, SrcRef::Stock, face(9.5, 0.0, None)).expect("zero Face");
    history.execute(&world, create);
    history.execute(&world, GenerateOperation::new(&world, FACE).expect("cache the old pass"));
    let entity = model::find_by_name(&world, FACE).expect("Face");
    let cache = model::toolpath_of(&world, &entity).expect("original cached Face");
    let mut old = model::operation_of(&world, &entity).expect("original Face");
    old.params = face(9.0, 0.5, None);
    old.stamp = operation::op_stamp(&world, &old, FACE);
    assert!(old.stamp.is_some(), "a stamp by itself does not prove the Face is valid");
    entity.entity_view(&world).set(old.clone());
    let text = project::save_text(&world).expect("save with the old parameter pair");
    let reopened = new_world();
    project::open(&reopened, &text).expect("open the saved invalid Face for repair");
    let entity = model::find_by_name(&reopened, FACE).expect("reopened Face");
    let saved = model::operation_of(&reopened, &entity).expect("reopened Face parameters");
    assert_eq!(saved.params, old.params);
    assert_eq!(saved.stamp, old.stamp);
    assert_eq!(saved.stamp, operation::op_stamp(&reopened, &saved, FACE));
    assert_eq!(model::toolpath_of(&reopened, &entity), Some(cache));
    reopened
}

#[test]
fn saved_unstaged_face_allowance_is_refused_by_generation() {
    let world = open_legacy_unstaged_allowance();
    assert_top_refusal(GenerateOperation::new(&world, FACE), "generation");
}

#[test]
fn saved_unstaged_face_allowance_with_matching_cache_cannot_post() {
    let world = open_legacy_unstaged_allowance();
    assert_top_refusal(posting::post_setup_unwritten(&world), "post cached path");
}

#[test]
fn saved_unstaged_face_allowance_is_refused_by_other_authoring_routes() {
    let world = open_legacy_unstaged_allowance();
    let mut history = History::default();
    let part = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 8.0));
    history.execute(&world, ImportModel::from_mesh("part", part));
    let entity = model::find_by_name(&world, "part").expect("part");
    let features = model::features_of(&world, &entity).expect("part features");
    let top = features.faces.iter().find(|face| face.normal[2] > 0.99).expect("top face");
    let pick = GeoSel { entity: "part".into(), feature: FeatureSel::Face(top.id) };
    assert_top_refusal(SetOperationGeometry::new(&world, FACE, vec![pick]), "change geometry");

    let src = SrcRef::Entity("part".into());
    assert_top_refusal(EditOperationLinks::new(&world, FACE, None, Some(src)), "change source");
    let entity = model::find_by_name(&world, TOOL).expect("original tool");
    let tool = model::tool_of(&world, &entity).expect("tool definition");
    history.execute(&world, AddTool::new(&world, "Second tool", tool).expect("replacement tool"));
    assert_top_refusal(EditOperationLinks::new(&world, FACE, Some("Second tool"), None), "change tool");

    history.execute(&world, CreateSetup::new(&world, Some("First"), None).expect("first setup"));
    history.execute(&world, CreateSetup::new(&world, Some("Second"), Some("First")).expect("cloned setup"));
    assert_top_refusal(SetOperationSetup::new(&world, FACE, Some("Second")), "change setup");

    let recipe = CutRecipe::capture(&world, FACE, "Face recipe").expect("read the old Face recipe");
    assert_top_refusal(ApplyCutRecipe::new(&world, &recipe, "Another Face", SrcRef::Stock), "apply old recipe");
    assert_top_refusal(SetOperationDoNotTouch::new(&world, FACE, Default::default()), "change Do not touch");
    assert_top_refusal(EditOperationParams::with_coolant(&world, FACE, Default::default()), "change coolant");
    assert_top_refusal(EditOperationParams::with_after(&world, FACE, Default::default()), "change the after action");
}

#[test]
fn undo_cannot_restore_saved_unstaged_face_allowance_after_repair() {
    let world = open_legacy_unstaged_allowance();
    let mut history = History::default();
    let repaired = face(9.0, 0.5, Some(10.0));
    let edit = EditOperationParams::new(&world, FACE, repaired.clone()).expect("repair by setting Top Z");
    history.execute(&world, edit);
    assert_top_refusal(history.try_undo(&world), "undo a parameter repair");
    assert_eq!(history.done_len(), 1, "refused undo must preserve the history entry");
    assert!(!history.can_redo(), "refused undo must leave the redo stack alone");
    let entity = model::find_by_name(&world, FACE).expect("reopened Face");
    assert_eq!(model::operation_of(&world, &entity).expect("repaired Face").params, repaired);
}

#[test]
fn undo_cannot_restore_saved_unstaged_face_allowance_after_removing_the_face() {
    let world = open_legacy_unstaged_allowance();
    let mut history = History::default();
    let part = cube(Point3::new(-10.0, -10.0, 0.0), Point3::new(10.0, 10.0, 8.0));
    history.execute(&world, ImportModel::from_mesh("part", part));
    let retype = ChangeOperationKind::new(&world, FACE, OpType::Pocket.ordinal()).expect("retype malformed Face");
    history.execute(&world, retype);
    assert_top_refusal(history.try_undo(&world), "undo a retype");
    let entity = model::find_by_name(&world, FACE).expect("retyped operation");
    assert_eq!(model::operation_of(&world, &entity).expect("retyped operation").params.kind(), OpType::Pocket);

    let world = open_legacy_unstaged_allowance();
    let mut history = History::default();
    let delete = DeleteOperation::new(&world, FACE).expect("delete malformed Face");
    history.execute(&world, delete);
    assert_top_refusal(history.try_undo(&world), "undo a delete operation");
    assert!(model::find_by_name(&world, FACE).is_none());

    let world = open_legacy_unstaged_allowance();
    let mut history = History::default();
    history.begin_group("Remove Face and stock");
    let delete = DeleteEntity::new(&world, FACE).expect("delete malformed Face entity");
    history.execute(&world, delete);
    let delete = DeleteEntity::new(&world, STOCK_NAME).expect("delete stock entity");
    history.execute(&world, delete);
    assert!(history.commit_group());
    assert_top_refusal(history.try_undo(&world), "undo a group containing a delete entity");
    assert!(model::find_by_name(&world, FACE).is_none());
    assert!(model::find_by_name(&world, STOCK_NAME).is_none(), "the undo group must be atomic");
}

#[test]
fn saved_face_floor_stock_at_top_names_depth_refusal_on_post() {
    let (world, mut history) = document();
    let create = CreateOperation::new(&world, FACE, TOOL, SrcRef::Stock, face(9.0, 0.0, Some(10.0)))
        .expect("staged Face");
    history.execute(&world, create);
    history.execute(&world, GenerateOperation::new(&world, FACE).expect("cache the pass"));
    let entity = model::find_by_name(&world, FACE).expect("Face");
    let mut bad = model::operation_of(&world, &entity).expect("stored Face");
    // The stamp stays the cached pass's, so the stored Face is stale. The
    // review hook is read before freshness; only it can name the depth here.
    bad.params = face(9.0, 1.0, Some(10.0));
    entity.entity_view(&world).set(bad);
    let text = project::save_text(&world).expect("save project");
    let reopened = new_world();
    project::open(&reopened, &text).expect("open saved invalid depth Face");
    let err = posting::post_setup_unwritten(&reopened)
        .expect_err("post refuses floor stock at Top Z")
        .to_string();
    // The review hook (`posting::review_problem_of`) answers with the
    // operation name and the refusal. With the hook silent the post stops
    // at the stale stamp ("inputs moved since generation") and never
    // reaches the height path that carries the same sentence.
    assert_eq!(
        err,
        format!("{FACE}: Floor stock puts the last cut at or above Top Z"),
        "expected the review hook's named depth refusal on post"
    );
}
