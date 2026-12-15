//! Start and exit picks through the app's chamfer planner (#3325).
//! Provenance: the suite's square-block fixture and our shared pick design.
//! Gate map (#3325): covers app::operation (generate, pick_kinds),
//! app::commands (CreateOperation), motion::machining2d (chamfer).

use super::*;
use camcraft_app::geo2d::Point2;
use camcraft_app::path_picks::PathPick;

fn picked_params(start: Option<Point2>, exit: Option<Point2>) -> OpParams {
    let mut params = params();
    let OpParams::Chamfer2D { picks, .. } = &mut params else {
        panic!("the fixture requires a 2D Chamfer");
    };
    picks.start.extend(start.map(PathPick::xy));
    picks.exit.extend(exit.map(PathPick::xy));
    params
}

#[test]
fn a_closed_chamfer_enters_and_leaves_at_the_picked_seam() {
    let seam = Point2::new(0.0, 20.0);
    for (start, exit) in [(Some(seam), Some(seam)), (Some(seam), None), (None, Some(seam))] {
        check_closed_seam(start, exit);
    }
}

fn check_closed_seam(start: Option<Point2>, exit: Option<Point2>) {
    let w = world();
    let params = picked_params(start, exit);
    let mut history = History::default();
    let cmd = CreateOperation::new(&w, "CHM", CONE, SrcRef::Entity("part".into()), params)
        .expect("a closed 2D Chamfer takes both picks");
    history.execute(&w, cmd);
    history.execute(&w, GenerateOperation::new(&w, "CHM").expect("generate"));
    let operation = model::find_by_name(&w, "CHM").expect("operation");
    let cached = model::toolpath_of(&w, &operation).expect("cached chamfer");
    let at_seam = |point: Point3| point.x.abs() < 1e-9 && (point.y - 20.0).abs() < 1e-9;
    let entry = cached
        .path
        .moves
        .iter()
        .find(|m| m.kind == MoveKind::Plunge)
        .expect("the path has an entry");
    assert!(at_seam(entry.to), "the plunge meets the pick: {entry:?}");
    let exit = corner_feeds(&cached.path)
        .into_iter()
        .last()
        .expect("the path cuts a circuit");
    assert!(at_seam(exit), "the final feed meets the pick: {exit:?}");
    assert!(posting::verification_gate(&w).is_empty(), "the picked chamfer passes the post gate");
}

#[test]
fn a_closed_chamfer_refuses_two_seams_on_one_loop() {
    let w = world();
    let mut op = op(
        SrcRef::Entity("part".into()),
        picked_params(Some(Point2::new(0.0, 20.0)), Some(Point2::new(20.0, 0.0))),
        AreaControls::default(),
    );
    op.tool = CONE.into();
    let why = run(&w, &op).expect_err("one complete circuit ends where it starts");
    assert!(why.contains("exit point") && why.contains("chamfer loop is closed"), "{why}");
}

#[test]
fn an_open_chamfer_refuses_a_pick_by_name() {
    let w = world();
    let mut op = op(
        SrcRef::Selection(vec![north(&w)]),
        picked_params(Some(Point2::new(0.0, 20.0)), None),
        AreaControls::default(),
    );
    op.tool = CONE.into();
    let why = run(&w, &op).expect_err("open-edge picks are outside this closed-loop implementation");
    assert!(why.contains("2D Chamfer") && why.contains("open edge run"), "{why}");
}

#[test]
fn generation_refuses_a_raw_tilted_chamfer_with_a_pick() {
    let w = world();
    let mut params = picked_params(Some(Point2::new(0.0, 20.0)), None);
    let OpParams::Chamfer2D { tilt, .. } = &mut params else {
        panic!("the fixture requires a 2D Chamfer");
    };
    *tilt = Some(camcraft_app::operation::Tilt {
        basis_version: 1,
        a_deg: 0.0,
        b_deg: 10.0,
        origin: [0.0; 3],
    });
    let mut op = op(SrcRef::Entity("part".into()), params, AreaControls::default());
    op.tool = CONE.into();
    let why = run(&w, &op).expect_err("raw operations use the same picked tilt limit");
    assert!(why.contains("start point") && why.contains("tilted (3+2) 2D Chamfer"), "{why}");
}
