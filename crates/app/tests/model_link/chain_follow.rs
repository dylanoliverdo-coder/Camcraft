//! #4215: chain picks follow the SolidCraft faces their edges join when a
//! `.sc` model imports again - in the face follow's pass, undo step,
//! review line and re-import report. A chain that cannot follow stays,
//! is named in the report and is refused at generate as before. The
//! matching rules themselves are pinned in
//! `camcraft_geometry::source_chains`'s tests.
//! Provenance: our own fixtures (`source_names`).

use camcraft_app::commands::History;
use camcraft_app::machining2d::Side;

use super::area_support::{
    AreaControls, BoundaryShape, OpType, contour, op, operation, pocket, rim_edge, run, sel,
};
use super::source_names::*;

const OP: &str = "op1";

/// The top edge of the block's front face (y = -20): its id moves when
/// the block gets wider.
fn front_edge(world: &flecs_ecs::prelude::World) -> camcraft_app::operation::FeatureSel {
    rim_edge(world, |q| (q[1] + 20.0).abs() < 1e-9)
}

/// The top edge of the block's left face (x = -20): carried.
fn left_edge(world: &flecs_ecs::prelude::World) -> camcraft_app::operation::FeatureSel {
    rim_edge(world, |q| (q[0] + 20.0).abs() < 1e-9)
}

/// The block with its record, and one 2D Contour on the front top edge.
fn contoured() -> (flecs_ecs::prelude::World, History) {
    let world = part_world(Some(plain(&block(40.0))));
    land_op(
        &world,
        OP,
        op(
            sel(PART, front_edge(&world)),
            contour(10.0, 8.0, Side::Outside),
            AreaControls::default(),
        ),
    );
    (world, History::default())
}

#[test]
fn a_chain_pick_follows_its_face_names_in_the_same_undo_step() {
    let (world, mut h) = contoured();
    let before = front_edge(&world);
    let (report, summary) = reimport(
        &world,
        &mut h,
        block(50.0),
        Some(reversed(&block(50.0), None)),
    );
    let after = front_edge(&world);
    assert_ne!(before, after, "the width change moved the edge's id");
    assert_eq!(src_of(&world, OP), vec![on_part(after.clone())]);
    assert_eq!(
        review_of(&world, OP),
        vec!["edge 'front | top' of 'part' followed by its SolidCraft name after the model was imported again".to_owned()]
    );
    assert_eq!(report.followed.len(), 1);
    assert_eq!(report.followed[0].kind, "edge");
    assert_eq!(report.followed[0].names, vec!["front | top".to_owned()]);
    assert!(report.lost.is_empty(), "{:?}", report.lost);
    assert!(
        summary.contains("1 pick followed by SolidCraft name"),
        "{summary}"
    );
    let j = report.to_json().expect("the import answer's picks");
    assert_eq!(j["followed"][0]["pick"], "edge");
    let o = op_of(&world, OP);
    run(&world, &o).expect("the followed edge generates");

    assert!(h.undo(&world));
    assert_eq!(
        src_of(&world, OP),
        vec![on_part(before)],
        "undo puts the old id back"
    );
    assert!(
        review_of(&world, OP).is_empty(),
        "and takes the review line away"
    );
    assert!(h.redo(&world));
    assert_eq!(
        src_of(&world, OP),
        vec![on_part(after)],
        "redo follows again"
    );
    assert_eq!(review_of(&world, OP).len(), 1);
}

#[test]
fn a_face_and_a_chain_pick_of_one_operation_share_one_review_line() {
    let world = part_world(Some(plain(&block(40.0))));
    let area = AreaControls {
        extra: vec![camcraft_app::operation::ExtraBoundary {
            mode: camcraft_app::operation::BoundaryMode::Include,
            shape: BoundaryShape::Picks(vec![on_part(front_edge(&world))]),
        }],
        ..AreaControls::default()
    };
    land_op(
        &world,
        OP,
        op(sel(PART, face(&world, TOP)), pocket(10.0, 5.0), area),
    );
    let mut h = History::default();
    let (report, _) = reimport(
        &world,
        &mut h,
        block(50.0),
        Some(reversed(&block(50.0), None)),
    );
    assert_eq!(report.followed.len(), 2, "{report:?}");
    let o = op_of(&world, OP);
    assert!(
        matches!(&o.area.extra[0].shape, BoundaryShape::Picks(p) if *p == vec![on_part(front_edge(&world))])
    );
    let review = review_of(&world, OP);
    assert_eq!(review.len(), 1, "{review:?}");
    assert!(
        review[0].starts_with("2 picks of 'part' followed by their SolidCraft names")
            && review[0].contains("face 'top'")
            && review[0].contains("edge 'front | top'"),
        "{}",
        review[0]
    );
}

#[test]
fn a_chain_pick_that_cannot_follow_stays_is_named_and_is_refused_at_generate() {
    let (world, mut h) = contoured();
    let before = front_edge(&world);
    run(&world, &op_of(&world, OP)).expect("the edge generates before the change");
    let (report, summary) = reimport(
        &world,
        &mut h,
        block(50.0),
        Some(reversed(&block(50.0), Some((FRONT, name("lid"))))),
    );
    assert_eq!(
        src_of(&world, OP),
        vec![on_part(before)],
        "the pick stays as it was"
    );
    assert!(review_of(&world, OP).is_empty());
    assert!(report.followed.is_empty());
    assert_eq!(report.lost.len(), 1);
    assert_eq!(report.lost[0].names, vec!["front | top".to_owned()]);
    assert_eq!(
        report.lost[0].why.as_deref(),
        Some("no edge joins these faces now")
    );
    assert!(
        summary.contains(
            "1 pick could not follow: edge 'front | top' in 'op1' (no edge joins these faces now)"
        ),
        "{summary}"
    );
    let j = report.to_json().expect("the import answer's picks");
    assert_eq!(j["lost"][0]["pick"], "edge");
    assert_eq!(j["lost"][0]["names"][0], "front | top");
    let why = run(&world, &op_of(&world, OP)).expect_err("a lost edge refuses");
    assert!(why.contains("no longer"), "{why}");
}

#[test]
fn a_carried_chain_and_a_model_without_a_record_behave_as_today() {
    // The x = -20 top edge keeps its id, and its pick.
    let world = part_world(Some(plain(&block(40.0))));
    let left = left_edge(&world);
    land_op(
        &world,
        OP,
        op(
            sel(PART, left.clone()),
            contour(10.0, 8.0, Side::Outside),
            AreaControls::default(),
        ),
    );
    let mut h = History::default();
    let (report, _) = reimport(
        &world,
        &mut h,
        block(50.0),
        Some(reversed(&block(50.0), None)),
    );
    assert_eq!(src_of(&world, OP), vec![on_part(left)]);
    assert!(report.is_empty() && review_of(&world, OP).is_empty());

    // No record on the old model: nothing follows, the phrase is today's.
    let world = part_world(None);
    let front = front_edge(&world);
    land_op(
        &world,
        OP,
        op(
            sel(PART, front.clone()),
            contour(10.0, 8.0, Side::Outside),
            AreaControls::default(),
        ),
    );
    let mut h = History::default();
    let (report, summary) = reimport(
        &world,
        &mut h,
        block(50.0),
        Some(reversed(&block(50.0), None)),
    );
    assert_eq!(src_of(&world, OP), vec![on_part(front)]);
    assert!(report.is_empty() && review_of(&world, OP).is_empty());
    assert!(!summary.contains("pick"), "{summary}");

    // An update with no record (an STL, a STEP): nothing follows.
    let (world, mut h) = contoured();
    let front = front_edge(&world);
    let (report, _) = reimport(&world, &mut h, block(50.0), None);
    assert_eq!(src_of(&world, OP), vec![on_part(front)]);
    assert!(report.is_empty() && review_of(&world, OP).is_empty());
}

#[test]
fn a_slot_whose_chain_pick_set_its_numbers_does_not_follow() {
    let world = part_world(Some(plain(&block(40.0))));
    let front = front_edge(&world);
    let params = operation::retype_params(&pocket(10.0, 5.0), OpType::Slot as usize);
    land_op(
        &world,
        OP,
        op(sel(PART, front.clone()), params, AreaControls::default()),
    );
    let mut h = History::default();
    let (report, _) = reimport(
        &world,
        &mut h,
        block(50.0),
        Some(reversed(&block(50.0), None)),
    );
    assert_eq!(src_of(&world, OP), vec![on_part(front)], "the pick stays");
    // #8811: the numbers are places on the old shape, so they ask.
    assert_eq!(review_of(&world, OP), [camcraft_app::commands::turn_places::VERSION]);
    assert_eq!(report.lost.len(), 1);
    let why = report.lost[0].why.as_deref().unwrap_or("");
    assert!(why.contains("set the operation's numbers"), "{why}");
}
