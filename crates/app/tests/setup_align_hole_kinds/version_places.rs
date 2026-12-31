//! #8811: an operation keeps the places that it stores (a hole list, a slot)
//! when a new version of its part comes in (`UpdateModel`). The version can
//! hold the shape turned or mirrored, and then a place is on a different
//! feature. So the operation asks for a review, in a pattern folder or not,
//! and the post waits.
//! Provenance: the steps of the issue, over the plate of the parent suite.
use super::turn::{drill_holes, upright_drill};
use super::turn_pattern::{notes, patterned};
use super::*;
use camcraft_app::commands::turn_places::VERSION as NOTE;
use camcraft_app::commands::{ImportFixture, MarkOperationReviewed, SetSetupProbeWorkOffset, UpdateModel};
use camcraft_app::project::{open, save_text};
use camcraft_app::setup;

/// The plate turned about Z through its centre (the origin).
pub(super) fn turned(deg: f64) -> Vec<Triangle> {
    let rot = setup_align::rotation_from_angles([0.0, 0.0, deg]).expect("turn");
    moved(target(), Point3::new(0.0, 0.0, 0.0), rot)
}

/// The plate mirrored in X: the two holes change places here too.
fn mirrored() -> Vec<Triangle> {
    let p = |q: Point3| Point3::new(-q.x, q.y, q.z);
    target().into_iter().map(|t| Triangle::new(p(t.a), p(t.c), p(t.b))).collect()
}

pub(super) fn update(world: &World, h: &mut History, name: &str, tris: Vec<Triangle>) {
    h.execute(world, UpdateModel::new(world, name, Mesh::from_facets(tris)).expect("the new version"));
}

pub(super) fn post(world: &World, h: &mut History) -> Result<String, String> {
    h.execute(world, GenerateOperation::new(world, "Cut").expect("the operation generates"));
    posting::post_setup_unwritten(world).map(|p| p.program).map_err(|e| e.to_string())
}

pub(super) fn own_notes(world: &World, op: &str) -> Vec<String> {
    model::operation_meta_of(world, &model::find_by_name(world, op).expect("the operation")).needs_review
}

/// The Drill of the issue on the hole at X-20 alone, in no folder.
fn one_hole() -> (World, History) {
    let (world, mut h) = upright_drill();
    keep_left(&world, &mut h);
    (world, h)
}

fn keep_left(world: &World, h: &mut History) {
    let entity = model::find_by_name(world, "Cut").expect("op");
    let mut op = model::operation_of(world, &entity).expect("params");
    let OpParams::Drill { holes, .. } = &mut op.params else { panic!("expected Drill") };
    holes.retain(|q| q.xy.x < 0.0);
    assert_eq!(holes.len(), 1, "the hole at X-20");
    h.execute(world, EditOperationParams::new(world, "Cut", op.params).expect("one hole"));
}

/// The hold of one new version, its review and its undo.
fn assert_asks(world: &World, h: &mut History, tris: Vec<Triangle>, what: &str) {
    let before = post(world, h).unwrap_or_else(|why| panic!("{what}: posts before the new version: {why}"));
    let holes = drill_holes(world);
    update(world, h, "part", tris);
    assert_eq!(drill_holes(world), holes, "{what}: the list is not guessed");
    let why = post(world, h).expect_err("the hole can be a different one");
    assert_eq!(own_notes(world, "Cut"), [NOTE], "{what}");
    assert!(why.contains("Cut") && why.contains(NOTE), "{what}: the operation is named: {why}");
    h.execute(world, MarkOperationReviewed::new(world, "Cut").expect("a note, not a refusal"));
    assert!(notes(world, "Cut").is_empty(), "{what}: reviewed");
    assert!(h.undo(world), "the review");
    assert_eq!(own_notes(world, "Cut"), [NOTE], "{what}: undo of the review");
    assert!(h.undo(world) && h.undo(world), "the path and the version");
    assert!(notes(world, "Cut").is_empty(), "{what}: undo removes the hold");
    assert_eq!(post(world, h).expect("posts after undo"), before, "{what}: the old shape, the old program");
}

/// The steps of the issue: on `main` each of these posted the old program.
#[test]
fn a_new_version_holds_a_drill_in_no_folder() {
    for (what, tris) in [("turned by 180", turned(180.0)), ("mirrored", mirrored())] {
        let (world, mut h) = one_hole();
        assert_asks(&world, &mut h, tris, what);
    }
}

#[test]
fn a_new_version_holds_a_drill_in_a_folder_of_one_copy() {
    for (what, tris) in [("turned by 180", turned(180.0)), ("mirrored", mirrored())] {
        let (world, mut h, _) = patterned(1);
        assert_asks(&world, &mut h, tris, what);
    }
}

/// A Drill that cuts the `FromModel` stock copy of the part.
#[test]
fn a_new_version_holds_a_drill_on_a_stock_copy() {
    let (p, tool) = params(OpType::Drill);
    let (world, mut h) = document(Case::Baked, tool);
    let from_model = StockShape::FromModel { source: "part".into() };
    h.execute(&world, SetStock::new(&world, from_model, Default::default()).expect("stock copy of the part"));
    detected(&world, &mut h, "Cut", tool, &SrcRef::Stock, p).expect("holes of the stock copy");
    keep_left(&world, &mut h);
    update(&world, &mut h, "part", turned(180.0));
    assert_eq!(own_notes(&world, "Cut"), [NOTE]);
    let why = post(&world, &mut h).expect_err("held");
    assert!(why.contains("Cut") && why.contains(NOTE), "{why}");
    assert!(h.undo(&world) && h.undo(&world), "the path and the version");
    assert!(own_notes(&world, "Cut").is_empty(), "undo");
}

/// Each kind that stores a place on the part asks: the two other hole
/// lists, and a slot, also one that cuts the box stock.
#[test]
fn each_kind_that_stores_a_place_asks() {
    for kind in [OpType::Bore, OpType::Thread] {
        let (p, tool) = params(kind);
        let (world, mut h) = document(Case::Baked, tool);
        let src = SrcRef::Entity("part".into());
        h.execute(&world, CreateOperation::new(&world, "Cut", tool, src.clone(), p.clone()).expect("create"));
        let found = operation::detect_holes(&world, "Cut", &p, Some("Setup1"), &src).expect("two upright holes");
        h.execute(&world, EditOperationParams::new(&world, "Cut", found.params).expect("the list"));
        update(&world, &mut h, "part", turned(180.0));
        assert_eq!(own_notes(&world, "Cut"), [NOTE], "{kind:?}");
    }
    let tool = "EM-0400-2FL";
    for src in [SrcRef::Entity("part".into()), SrcRef::Stock] {
        let (world, mut h) = document(Case::Baked, tool);
        let slot = retype_params(&contour_params(), OpType::Slot as usize);
        h.execute(&world, CreateOperation::new(&world, "Slot", tool, src.clone(), slot).expect("slot"));
        h.execute(&world, CreateOperation::new(&world, "Outside", tool, src.clone(), contour_params()).expect("contour"));
        update(&world, &mut h, "part", turned(180.0));
        assert_eq!(own_notes(&world, "Slot"), [NOTE], "{src:?}: a slot stores its two ends");
        assert!(own_notes(&world, "Outside").is_empty(), "{src:?}: a contour reads the new shape");
    }
}

/// The same shape again, a part that the operation does not cut, and a
/// fixture beside the block ask nothing.
#[test]
fn a_new_version_that_moves_no_place_asks_nothing() {
    let (world, mut h) = one_hole();
    let before = post(&world, &mut h).expect("posts");
    update(&world, &mut h, "part", target());
    assert!(notes(&world, "Cut").is_empty(), "the same shape");
    assert_eq!(post(&world, &mut h).expect("still posts"), before);
    h.execute(&world, ImportModel::from_mesh("other", Mesh::from_facets(target())));
    update(&world, &mut h, "other", turned(90.0));
    assert!(notes(&world, "Cut").is_empty(), "the operation does not cut the other model");
    // A slot on the box stock takes its places from the part, not from a vise beside it.
    let tool = "EM-0400-2FL";
    let (world, mut h) = document(Case::Baked, tool);
    let beside = |tris| moved(tris, Point3::new(200.0, 0.0, 0.0), [0.0, 0.0, 0.0, 1.0]);
    let vise = |tris| ImportModel::from_mesh("Vise", Mesh::from_facets(beside(tris)));
    h.execute(&world, ImportFixture::new(&world, vise(target()), None).expect("fixture"));
    let slot = retype_params(&contour_params(), OpType::Slot as usize);
    h.execute(&world, CreateOperation::new(&world, "Slot", tool, SrcRef::Stock, slot).expect("slot"));
    h.execute(&world, ImportFixture::new(&world, vise(turned(180.0)), None).expect("a new version of the fixture"));
    assert!(own_notes(&world, "Slot").is_empty(), "a fixture");
}

/// The hold stays in a saved file, once, and only the review ends it: an
/// edit of the list can keep the old place.
#[test]
fn the_hold_stays_in_the_file_and_through_an_edit() {
    let (world, mut h) = one_hole();
    update(&world, &mut h, "part", turned(180.0));
    update(&world, &mut h, "part", mirrored());
    assert_eq!(own_notes(&world, "Cut"), [NOTE], "one note for two versions");
    let read = new_world();
    open(&read, &save_text(&world).expect("save")).expect("open");
    assert_eq!(own_notes(&read, "Cut"), [NOTE], "the file keeps the hold");
    let mut h = History::default();
    let entity = model::find_by_name(&read, "Cut").expect("op");
    let mut op = model::operation_of(&read, &entity).expect("params");
    let OpParams::Drill { holes, .. } = &mut op.params else { panic!("expected Drill") };
    holes[0].floor_z += 1.0;
    h.execute(&read, EditOperationParams::new(&read, "Cut", op.params).expect("a depth"));
    assert_eq!(own_notes(&read, "Cut"), [NOTE], "a depth is not a check of the place");
    h.execute(&read, MarkOperationReviewed::new(&read, "Cut").expect("reviewed"));
    let again = new_world();
    open(&again, &save_text(&read).expect("save")).expect("open");
    assert!(notes(&again, "Cut").is_empty(), "the file keeps the review");
}

/// A tilted plane is a place of the document that a turn of the setup leaves alone
/// (`stores_places`), but a new version of the part asks for it (`holds_place`).
#[test]
fn a_new_version_holds_a_tilted_operation() {
    for src in [SrcRef::Entity("part".into()), SrcRef::Stock] {
        let (world, mut h) = document(Case::Baked, "EM-0400-2FL");
        let mut p = contour_params();
        let OpParams::Contour { tilt, .. } = &mut p else { panic!("expected Contour") };
        *tilt = Some(operation::Tilt { basis_version: 1, a_deg: 0.0, b_deg: 10.0, origin: [0.0, 0.0, 5.0] });
        h.execute(&world, CreateOperation::new(&world, "Tilted", "EM-0400-2FL", src.clone(), p).expect("tilted"));
        update(&world, &mut h, "part", turned(180.0));
        assert_eq!(own_notes(&world, "Tilted"), [NOTE], "{src:?}");
    }
}

/// The probe that the setup makes finds its target again at each generation. The
/// same probe made by the user has its target as a stored place.
#[test]
fn a_new_version_asks_for_the_probe_of_the_user_and_not_for_that_of_the_setup() {
    let (world, mut h) = document(Case::Baked, "EM-0400-2FL");
    h.execute(&world, AddTool::new(&world, "PROBE-4", camcraft_app::tools::probe_tool(4.0, 30.0)).expect("probe"));
    h.execute(&world, SetSetupProbeWorkOffset::new(&world, Some("Setup1"), true).expect("probe the work offset"));
    let is_managed = |e: &_| model::operation_meta_of(&world, e).setup_work_offset_probe;
    let (managed, e) = setup::operation_order(&world).into_iter().find(|(_, e)| is_managed(e)).expect("the probe of the setup");
    let op = model::operation_of(&world, &e).expect("params");
    h.execute(&world, CreateOperation::new(&world, "Mine", &op.tool, op.src.clone(), op.params.clone()).expect("the probe of the user"));
    update(&world, &mut h, "part", turned(180.0));
    assert!(own_notes(&world, &managed).is_empty(), "the probe of the setup");
    assert_eq!(own_notes(&world, "Mine"), [NOTE], "the probe of the user");
}
