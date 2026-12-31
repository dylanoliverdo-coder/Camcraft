//! Another source under a page: what each kind of operation does with its places. A
//! start that Generate moves to the path can be beside the body, and what is cut
//! where it stands can not.
//! Gate map: covers app::commands::turn_places.
//! Provenance: our own operation kinds; the distances are by hand.

use super::super::carry_points;
use super::{Lost, judged};
use crate::commands::{AddTool, CreateSetup, History, ImportModel};
use crate::geo2d::Point2;
use crate::geometry::{Point3, cube};
use crate::operation::{JetTabsOp, KindInfo, OpParams, OpType, SrcRef, WireFourAxis, WireSyncPair, WireTabs, seed_params};
use crate::path_picks::PathPick;
use crate::plasma::ActionPoint;
use crate::schema::{Location, Operation};

/// Generate puts the start and the exit of these kinds on the path, on an edge, on a
/// hole, on an end or on a corner. No other kind does.
const MOVED: [OpType; 16] = [
    OpType::Contour, OpType::Contour5D, OpType::PlasmaProfile, OpType::WaterjetProfile, OpType::Drill, OpType::Bore, OpType::Thread, OpType::Slot,
    OpType::TrochoidalSlot, OpType::Trace, OpType::Engrave, OpType::Chamfer2D, OpType::Deburr, OpType::Face, OpType::Finish3D, OpType::Parallel5D,
];

/// Each place that the kind can have, at X16 to X20. The body ends at X23.
fn places(kind: OpType) -> OpParams {
    let mut p = seed_params(kind.ordinal());
    if let Some(picks) = p.path_picks_mut() {
        picks.start.push(PathPick::xy(Point2::new(17.0, 4.0)));
        picks.exit.push(PathPick::xy(Point2::new(18.0, 4.0)));
        picks.tabs.push(PathPick::xy(Point2::new(20.0, 4.0)));
    }
    let tabs = Some(JetTabsOp { count: 1, width: 2.0, at: vec![[19.0, 5.0]], ..Default::default() });
    let action = ActionPoint { at: Point2::new(18.0, -5.0), length: 5.0, feed: 0.5, thc_lock: true, signal: None };
    let (a, b) = (Point2::new(16.0, 2.0), Point2::new(20.0, 2.0));
    match &mut p {
        OpParams::PlasmaProfile(o) => (o.tabs, o.rules.actions) = (tabs, vec![action]),
        OpParams::LaserProfile(o) => (o.tabs, o.rules.actions) = (tabs, vec![action]),
        OpParams::WaterjetProfile(o) => (o.tabs, o.rules.actions) = (tabs, vec![action]),
        OpParams::WireContour(w) => {
            w.tabs = Some(WireTabs { at: vec![[19.0, 5.0]], ..Default::default() });
            w.four_axis = Some(WireFourAxis { sync: vec![WireSyncPair { upper: Some([18.0, 2.0]), lower: Some([18.0, 2.0]) }], ..Default::default() });
        }
        OpParams::Circular { center, .. } => *center = a,
        OpParams::Slot { a: x, b: y, .. } | OpParams::TrochoidalSlot { a: x, b: y, .. } => (*x, *y) = (a, b),
        OpParams::SlotUndercut(s) => (s.a, s.b) = (a, b),
        OpParams::Probe { target, .. } => target[0] = 18.0,
        OpParams::SinkerBurn(b) => (b.x, b.y) = (18.0, 2.0),
        OpParams::SinkerSideBurn(s) => (s.burn.x, s.burn.y) = (18.0, 2.0),
        OpParams::RotaryGuided { axial_window, .. } => *axial_window = Some([1.0, 9.0]),
        _ => {}
    }
    p
}

#[test]
fn each_kind_keeps_only_a_start_that_generate_moves() {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("b", cube(Point3::new(23.0, -20.0, 0.0), Point3::new(63.0, 20.0, 20.0))));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0400-2FL").expect("a tool").1;
    h.execute(&world, AddTool::new(&world, "EM-0400-2FL", tool).expect("tool"));
    let on = |params: &OpParams, base: &OpParams| {
        let op = Operation {
            tool: "EM-0400-2FL".into(), src: SrcRef::Entity("b".into()), params: params.clone(), stamp: None, setup: Some("Setup1".into()),
            area: Default::default(), coolant: Default::default(), after: Default::default(), suppressed: false, spindle_rpm: None,
        };
        judged(&world, &op, params, base).0
    };
    let mut wrong = Vec::new();
    for kind in KindInfo::ALL.iter().map(|k| k.ty) {
        let (base, params) = (seed_params(kind.ordinal()), places(kind));
        let [_, start, exit, tabs, points] = on(&params, &base);
        let kept = MOVED.contains(&kind);
        let (has, picks) = (params.path_picks(), |lost: bool, any: bool| any && lost == kept);
        if picks(start, !has.start.is_empty()) || picks(exit, !has.exit.is_empty()) {
            wrong.push(format!("{kind:?}: a start is lost: {start}, an exit: {exit}"));
        }
        // 3 to 7 mm beside the body, and the reach of a start is 8 mm.
        let stands = params != { let mut p = base.clone(); if let Some(q) = p.path_picks_mut() { *q = params.path_picks(); } p };
        if (stands || !has.tabs.is_empty()) && !(tabs || points) {
            wrong.push(format!("{kind:?}: a place that is cut where it stands stays"));
        }
        // 30 mm on, in the plan of the body: every point stays.
        let mut there = params.clone();
        if carry_points(&mut there, Location { pos: Point3::new(20.0, 0.0, 0.0), ..Default::default() }).is_ok() && super::marks(&there).is_some() && on(&there, &base)[1..].contains(&true) {
            wrong.push(format!("{kind:?}: a place in the body is lost"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Only another place answers a lost one: the feed of the same action point does not.
#[test]
fn a_feed_beside_a_point_is_no_new_place() {
    let base = places(OpType::PlasmaProfile);
    let with = |feed: f64, x: f64| {
        let mut p = base.clone();
        let OpParams::PlasmaProfile(o) = &mut p else { panic!("a plasma cut") };
        (o.rules.actions[0].feed, o.rules.actions[0].at.x) = (feed, x);
        Lost::again(&base, &p).0
    };
    assert_eq!(with(0.8, 18.0), [false; 5]);
    assert_eq!(with(0.5, 19.0), [false, false, false, false, true]);
}
