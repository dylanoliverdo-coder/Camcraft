//! Pins of the live rotary read's memos (#7667): the law runs once for
//! one full input, on whatever thread, each input counts, and a read
//! that was refused is tried again. And of the two ways out of the read:
//! an operation whose inputs moved is not read, and inputs that cannot be
//! read hold the post. Our own fixtures.

use std::cell::Cell;

use super::*;
use crate::cl::Move;
use crate::geometry::{Point3, cube};

fn path(axis: [f64; 3], rotary: Option<f64>) -> Toolpath {
    let m = Move { rotary, kind: MoveKind::Feed, from: Point3::ZERO, to: Point3::new(1.0, 0.0, 0.0), feed: Some(100.0), arc: None, axis: Some(axis) };
    Toolpath { moves: vec![m], ..Toolpath::default() }
}

#[test]
fn the_law_runs_once_for_one_input_and_each_input_counts() {
    let mesh = |z: f64| cube(Point3::ZERO, Point3::new(1.0, 1.0, z)).facets.to_vec();
    let (part, other) = (mesh(1.0), mesh(2.0));
    let up = [0.0, 0.0, 1.0];
    // Whether the law ran for this input.
    let ran = |p: &Toolpath, meshes: (&[Triangle], Option<&[Triangle]>), rest: &str| {
        let runs = Cell::new(false);
        let w = once(p, meshes, rest, || { runs.set(true); vec![Warning::Gouge { at: 7 }] });
        assert_eq!(w, vec![Warning::Gouge { at: 7 }]);
        runs.get()
    };
    let p = path(up, None);
    assert!(ran(&p, (&part, None), "rotary_live pin"));
    assert!(!ran(&p, (&part, None), "rotary_live pin"));
    let there = std::thread::scope(|s| s.spawn(|| ran(&p, (&part, None), "rotary_live pin")).join());
    assert_eq!(there.ok(), Some(false), "the generating worker pays for the reader");
    assert!(ran(&p, (&part, None), "rotary_live pin, another chain"));
    assert!(ran(&p, (&other, None), "rotary_live pin"));
    assert!(ran(&p, (&part, Some(&other)), "rotary_live pin"));
    assert!(ran(&path([0.0, 1.0, 0.0], None), (&part, None), "rotary_live pin"));
    assert!(ran(&path(up, Some(0.0)), (&part, None), "rotary_live pin"));
}

#[test]
fn a_refused_read_is_tried_again() {
    let key = 0x7667;
    let gouge = vec![Warning::Gouge { at: 3 }];
    assert!(kept_or(key, || Err(GenError::Invalid("the machine states no nose_to_axis".into()))).is_err());
    assert_eq!(kept_or(key, || Ok(gouge.clone())).ok(), Some(gouge.clone()), "read again once it can be");
    assert_eq!(kept_or(key, || Err(GenError::Invalid("not run".into()))).ok(), Some(gouge), "then kept");
}

/// A 10 mm cube about the origin and a 6 mm ball, one cut through the
/// middle of the cube that turns the pose about X and Y, and a Rotary
/// Contour of it from `top` that is up to date. With no `stock` its radial
/// heights have nothing to stand on.
fn cut_through_a_cube(stock: bool, top: f64) -> (World, Operation, Toolpath) {
    use crate::commands::{AddTool, History, ImportModel, SetStock};
    use crate::operation::{Height, OpParams, OpType, SrcRef, seed_params};
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-5.0, -5.0, -5.0), Point3::new(5.0, 5.0, 5.0))));
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "BN-0600").map(|(_, t)| t).expect("ball");
    h.execute(&world, AddTool::new(&world, "BN-0600", tool).expect("tool"));
    if stock {
        let shape = crate::stock::StockShape::FromModel { source: "part".into() };
        h.execute(&world, SetStock::new(&world, shape, Default::default()).expect("stock"));
    }
    let mut params = seed_params(OpType::RotaryContour.ordinal());
    let OpParams::RotaryContour { top_z, bottom_z, clearance_z, stated_axis, .. } = &mut params else { panic!("a Rotary Contour") };
    (*top_z, *bottom_z, *clearance_z, *stated_axis) = (Height::fixed(top), Height::fixed(-5.0), Height::fixed(30.0), Some([1.0, 0.0, 0.0]));
    let src = SrcRef::Entity("part".into());
    let stamp = super::super::current_stamp(&world, "BN-0600", &src, &params, "RC", None);
    assert!(stamp.is_some(), "the inputs have a stamp");
    let op = Operation { tool: "BN-0600".into(), src, params, stamp, setup: None, area: Default::default(), coolant: Default::default(), after: Default::default(), suppressed: false, spindle_rpm: None };
    let mut p = path([0.0, 0.0, 1.0], None);
    p.moves.push(Move { axis: Some([0.6, 0.0, 0.8]), from: p.moves[0].to, to: Point3::ZERO, ..p.moves[0] });
    (world, op, p)
}

fn added(world: &World, op: &Operation, p: &Toolpath) -> Vec<Warning> {
    let mut out = Vec::new();
    add(world, "RC", op, p, &mut out);
    out
}

#[test]
fn an_operation_whose_inputs_moved_is_not_read() {
    let (world, mut op, p) = cut_through_a_cube(true, 5.0);
    let job = super::super::collect_job(&world, &op, "RC").map(|_| ());
    assert_eq!(job.map_err(|e| e.to_string()), Ok(()), "the fixture's job can be read");
    assert_eq!(added(&world, &op, &p), vec![Warning::Gouge { at: 0 }, Warning::Gouge { at: 1 }], "up to date: read");
    // The path was made for other numbers: the post refuses it as out of
    // date, and no finding of a path that never posts is shown.
    let of_other_inputs = cut_through_a_cube(true, 4.0).1.stamp;
    assert_ne!(op.stamp, of_other_inputs);
    for stamp in [of_other_inputs, None] {
        op.stamp = stamp;
        assert_eq!(added(&world, &op, &p), vec![]);
    }
}

#[test]
fn inputs_that_cannot_be_read_hold_the_post() {
    // No stock for the clearance radius: the job cannot be collected, so
    // nothing says that the flute is clear on this machine.
    let (world, op, p) = cut_through_a_cube(false, 5.0);
    assert!(super::super::collect_job(&world, &op, "RC").is_err(), "the fixture's job is refused");
    let w = added(&world, &op, &p);
    assert_eq!(w, vec![Warning::EnvelopeUnjudged { at: 0, why: EnvelopeUnjudgedWhy::Unjudgeable }]);
    assert!(w.iter().all(Warning::blocks_post));
}
