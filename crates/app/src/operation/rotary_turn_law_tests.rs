//! Pin of the two rotary laws together: the turn that the joints make (#9876),
//! read in the true round of a declared stock (#9852). A disc of R 94 stands
//! across the axis of the turn with a side of its mesh at each end, so it goes
//! 0.45 mm out over its mesh there. The shank turns back through that metal.
//! Provenance: our own fixture.

use super::*;
use crate::cl::{tilt_chain::chain_axis, Move, MoveKind};
use crate::commands::{AddTool, CreateOperation, History, ImportModel, SetStock};
use crate::geometry::{cube, quat_from_axis_angle, Point3};
use crate::operation::{seed::seed_params, OpParams, OpType, SrcRef};
use crate::schema::Location;
use crate::stock::StockShape;

/// The radius of the disc, mm.
const R: f64 = 94.0;

/// A disc on a small part, a 6 mm ball under a 6 mm shank, one rotary operation.
fn world() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    let part = cube(Point3::new(-10.0, -4.0, -4.0), Point3::new(10.0, 4.0, 4.0));
    h.execute(&world, ImportModel::from_mesh("part", part));
    let side_on_x = Location { pos: Point3::new(0.0, 0.0, -10.0), rot: quat_from_axis_angle(2, std::f64::consts::PI / 32.0) };
    h.execute(&world, SetStock::new(&world, StockShape::Cylinder { diameter: 2.0 * R, height: 20.0 }, side_on_x).expect("stock"));
    let mut ball = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("catalog ball");
    (ball.flute_len, ball.shank_d, ball.shank_len) = (10.0, 6.0, 60.0);
    (ball.holder_d, ball.holder_len) = (10.0, 20.0);
    h.execute(&world, AddTool::new(&world, "ball", ball).expect("tool"));
    let mut p = seed_params(OpType::RotaryParallel.ordinal());
    let OpParams::RotaryParallel { stated_axis, .. } = &mut p else { unreachable!("the parallel params") };
    *stated_axis = Some([1.0, 0.0, 0.0]);
    h.execute(&world, CreateOperation::new(&world, "OP", "ball", SrcRef::Entity("part".into()), p).expect("create"));
    world
}

/// A rapid under the disc from A178 to A-178, the side of the tool at `side` on X.
fn under(side: f64) -> Toolpath {
    let stand = |deg: f64| {
        let n = chain_axis([deg, 0.0]);
        (Point3::new(side + 3.0, 15.0 * n[1], 15.0 * n[2]), n)
    };
    let ((p, u), (q, v)) = (stand(178.0), stand(-178.0));
    let rapid = |from, to, axis| Move { axis: Some(axis), ..Move::new(MoveKind::Rapid, from, to, None) };
    Toolpath::new(vec![rapid(p, p, u), rapid(p, q, v)])
}

#[test]
fn a_long_turn_through_the_metal_between_a_round_and_its_mesh_is_held() {
    let world = world();
    let e = crate::setup::operation_order(&world).into_iter().next().expect("the operation").1;
    let op = model::operation_of(&world, &e).expect("the operation");
    let joints = [Some([178.0, 0.0]), Some([-178.0, 0.0])];
    let judge = |side: f64| problem(&world, "OP", &op, &under(side), &joints);

    let end_of_mesh = R * (std::f64::consts::PI / 32.0).cos();
    let side = end_of_mesh + 0.05;
    let why = judge(side).expect("the shank turns back through the disc");
    assert!(why.contains("move 2") && why.contains("from A178 B0 to A-178 B0") && why.contains("goes through the stock"), "{why}");

    // Past the true round the same turn is clear.
    assert_eq!(judge(R + 0.05), None);

    // Each law alone is silent: the turn in the mesh, and the letters in the round.
    let job = super::super::collect_job(&world, &op, "OP").expect("a job");
    let (part, stock) = (&job.material.facets, job.stock_facets.as_deref());
    let round = verify::RoundBar::of(stock.expect("the stock"));
    assert!(round.is_some(), "the stock is a declared round");
    let ax = verify::RotaryAxis { origin: Point3::ZERO, dir: [1.0, 0.0, 0.0] };
    let (cutter, law) = (verify::Cutter::of(&job.tool), rotary_law::law_of(0.01, 0.0));
    assert_eq!(verify::rapid_turn_hit(&under(side), &joints, &ax, (stock, None), part, &cutter, &law), Ok(None));
    assert_eq!(verify::rotary_hits_in(&under(side), &ax, (stock, round), part, &cutter, &law), vec![]);
}
