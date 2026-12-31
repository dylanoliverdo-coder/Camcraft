//! #6387 slice 1: the edit state of an operation agrees with the post
//! gate. Each state comes from one freshness verdict, so a state that
//! blocks the post never reads as current, and a current state is the
//! only one that the freshness clause of the post lets pass.
//! Provenance: our own synthetic stock and boxes; no vendor material.

use camcraft_app::commands::{
    AddTool, CommandError, CreateOperation, DeleteEntity, EditOperationLinks, GenerateOperation, History,
    ImportModel, RecordGenerationFailure, SetOperationGeometry, SetStock,
};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{self, EditState, FeatureSel, GeoSel, Height, HeightReference, OpParams, OpType, SrcRef};
use camcraft_app::schema::{Location, STOCK_NAME};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;
use camcraft_app::posting;
use flecs_ecs::prelude::World;

const TOOL: &str = "EM-0400-2FL";
const SECOND_TOOL: &str = "Second tool";
const FACE: &str = "Face";
/// The typed Face depth that a re-pick must keep.
const DEPTH: f64 = 9.0;

fn stock(dz: f64) -> StockShape {
    StockShape::Box { dx: 20.0, dy: 20.0, dz }
}

/// The top face of `body`.
fn top_of(world: &World, body: &str) -> GeoSel {
    let entity = model::find_by_name(world, body).expect("body");
    let features = model::features_of(world, &entity).expect("body features");
    let top = features.faces.iter().find(|face| face.normal[2] > 0.99).expect("top face");
    GeoSel { entity: body.into(), feature: FeatureSel::Face(top.id) }
}

fn face_params() -> OpParams {
    let mut params = operation::seed_params(OpType::Face.ordinal());
    let OpParams::Face { clearance_z, cut_z, .. } = &mut params else {
        panic!("Face seed");
    };
    *clearance_z = Height::fixed(30.0);
    *cut_z = Height::fixed(DEPTH);
    params
}

/// Two boxes with the same bounds, and a Face on the top of box "a",
/// not generated yet.
fn document() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, stock(10.0), Location::default()).expect("stock"));
    let (_, tool) = catalog().into_iter().find(|(name, _)| *name == TOOL).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool.clone()).expect("tool"));
    h.execute(&world, AddTool::new(&world, SECOND_TOOL, tool).expect("second tool"));
    for body in ["a", "b"] {
        h.execute(&world, ImportModel::from_mesh(body, cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 8.0))));
    }
    let src = SrcRef::Selection(vec![top_of(&world, "a")]);
    h.execute(&world, CreateOperation::new(&world, FACE, TOOL, src, face_params()).expect("create Face"));
    (world, h)
}

fn generate(world: &World, h: &mut History) {
    h.execute(world, GenerateOperation::new(world, FACE).expect("generate Face"));
}

fn state(world: &World) -> EditState {
    operation::edit_state_of(world, &model::find_by_name(world, FACE).expect("op"))
}

fn kept(world: &World) -> Vec<Height> {
    operation::kept_overrides(world, &model::find_by_name(world, FACE).expect("op"))
}

/// The state, checked against the freshness clause of the post: the
/// state blocks exactly when the gate refuses, and the refusal is the
/// gate's text for the `OpStatus` that the state comes from.
fn checked(world: &World, step: &str) -> EditState {
    let st = state(world);
    let gate = posting::program_ops(world);
    assert_eq!(st.blocks_post(), gate.is_err(), "{step}: state {st:?} and gate {gate:?} disagree");
    let advice = match &st {
        EditState::Current => return st,
        EditState::NoPath => "generate it first",
        EditState::Regenerate | EditState::RerunCheck | EditState::UnresolvedSelection(_) => "regenerate before posting",
        EditState::Failed => "its last generation failed",
    };
    let why = gate.err().unwrap_or_default();
    assert!(why.contains(FACE) && why.contains(advice), "{step}: state {st:?} wants {advice:?}, gate says {why:?}");
    st
}

#[test]
fn every_edit_state_blocks_the_post_exactly_when_the_gate_refuses() {
    let (world, mut h) = document();
    assert_eq!(checked(&world, "not generated"), EditState::NoPath);

    generate(&world, &mut h);
    assert_eq!(checked(&world, "generated"), EditState::Current);

    h.execute(&world, EditOperationLinks::new(&world, FACE, Some(SECOND_TOOL), None).expect("change tool"));
    assert_eq!(checked(&world, "tool changed"), EditState::Regenerate);
    assert!(h.undo(&world), "undo");
    assert_eq!(checked(&world, "tool change undone"), EditState::Current);

    h.execute(&world, DeleteEntity::new(&world, "a").expect("delete the picked body"));
    let st = checked(&world, "picked body deleted");
    assert!(matches!(&st, EditState::UnresolvedSelection(why) if why.contains("'a' was deleted")), "{st:?}");
    assert!(h.undo(&world), "undo");

    generate(&world, &mut h);
    let err = CommandError::Invalid("pinned failure".into());
    h.execute(&world, RecordGenerationFailure::new(&world, FACE, &err).expect("record a failure"));
    assert_eq!(checked(&world, "generation failed"), EditState::Failed);
}

#[test]
fn a_re_pick_keeps_the_typed_face_depth_and_each_edit_reads_its_own_state() {
    let (world, mut h) = document();
    generate(&world, &mut h);
    assert_eq!(checked(&world, "generated"), EditState::Current);
    assert!(kept(&world).contains(&Height::fixed(DEPTH)), "typed depth is kept: {:?}", kept(&world));

    // A different feature with the same bounds: the pick moved, the
    // typed depth stays, and the path must be made again.
    h.execute(&world, SetOperationGeometry::new(&world, FACE, vec![top_of(&world, "b")]).expect("re-pick"));
    assert_eq!(checked(&world, "re-picked"), EditState::Regenerate);
    assert!(kept(&world).contains(&Height::fixed(DEPTH)), "re-pick keeps the depth: {:?}", kept(&world));

    generate(&world, &mut h);
    assert_eq!(checked(&world, "re-picked and generated"), EditState::Current);

    h.execute(&world, SetStock::new(&world, stock(12.0), Location::default()).expect("taller stock"));
    assert_eq!(checked(&world, "stock changed"), EditState::Regenerate);
    assert!(kept(&world).contains(&Height::fixed(DEPTH)), "stock edit keeps the depth");

    generate(&world, &mut h);
    h.execute(&world, EditOperationLinks::new(&world, FACE, Some(SECOND_TOOL), None).expect("change tool"));
    assert_eq!(checked(&world, "tool changed"), EditState::Regenerate);
    assert!(kept(&world).contains(&Height::fixed(DEPTH)), "tool edit keeps the depth");
}

#[test]
fn a_stock_source_keeps_no_override_and_a_missing_op_has_no_path() {
    let (world, _) = document();
    let stock_face = CreateOperation::new(&world, "Stock face", TOOL, SrcRef::Stock, face_params()).expect("stock Face");
    let mut h = History::default();
    h.execute(&world, stock_face);
    let e = model::find_by_name(&world, "Stock face").expect("op");
    assert!(operation::kept_overrides(&world, &e).is_empty(), "no re-pick, so nothing is kept");
    let tool = model::find_by_name(&world, TOOL).expect("tool entity");
    assert_eq!(operation::edit_state_of(&world, &tool), EditState::NoPath, "a non-operation has no path");
    assert!(operation::kept_overrides(&world, &tool).is_empty(), "a non-operation keeps nothing");
}

/// A stock-sourced Face whose clearance is measured from its selection
/// (the stock is the selection of a stock source), and a sibling measured
/// from the stock top. Deleting the stock stales both for the same cause.
/// Neither has a pick, so neither may read as an unresolved selection.
#[test]
fn a_stock_source_never_reads_as_an_unresolved_selection() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, stock(10.0), Location::default()).expect("stock"));
    let (_, tool) = catalog().into_iter().find(|(name, _)| *name == TOOL).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    let sibling = "Stock top face";
    for (name, reference) in [(FACE, HeightReference::TopOfSelection), (sibling, HeightReference::TopOfStock)] {
        let mut params = face_params();
        let OpParams::Face { clearance_z, .. } = &mut params else {
            panic!("Face params");
        };
        *clearance_z = Height::of(reference, 5.0);
        h.execute(&world, CreateOperation::new(&world, name, TOOL, SrcRef::Stock, params).expect("create Face"));
        h.execute(&world, GenerateOperation::new(&world, name).expect("generate Face"));
    }
    assert_eq!(checked(&world, "generated"), EditState::Current);
    h.execute(&world, DeleteEntity::new(&world, STOCK_NAME).expect("delete the stock"));
    for name in [FACE, sibling] {
        let e = model::find_by_name(&world, name).expect("op");
        assert_eq!(operation::edit_state_of(&world, &e), EditState::Regenerate, "{name}: no pick, so no pick advice");
    }
    assert!(posting::program_ops(&world).is_err(), "a deleted stock blocks the post");
}

#[test]
fn a_deleted_source_body_is_an_unresolved_selection() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, stock(10.0), Location::default()).expect("stock"));
    let (_, tool) = catalog().into_iter().find(|(name, _)| *name == TOOL).expect("catalog tool");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    h.execute(&world, ImportModel::from_mesh("b", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 8.0))));
    let src = SrcRef::Entity("b".into());
    h.execute(&world, CreateOperation::new(&world, FACE, TOOL, src, face_params()).expect("create Face"));
    generate(&world, &mut h);
    assert_eq!(checked(&world, "generated"), EditState::Current);
    assert!(kept(&world).is_empty(), "a body source has no re-pick");
    h.execute(&world, DeleteEntity::new(&world, "b").expect("delete the source body"));
    let st = checked(&world, "source body deleted");
    assert!(matches!(&st, EditState::UnresolvedSelection(why) if why.contains("'b' was deleted")), "{st:?}");
}
