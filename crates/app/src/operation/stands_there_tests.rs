//! Review of e366310f95 (#10200): only the rapid reading covers whole columns, so only it may take a grid that is cut to the box
//! of the block. A holder that stands a little in the uncut wall behind a cut strip holds each move. Our own synthetic fixture.
//!
//! Gate map (#10200): covers app::operation (stands_there), app::rest (cuts_there).

use flecs_ecs::prelude::World;

use super::*;
use crate::cl::{Move, MoveKind};
use crate::commands::{ActivateSetup, AddTool, CreateOperation, CreatePatternFolder, CreateSetup, GenerateOperation, History, ImportModel, SetSetupStockSource, SetStock};
use crate::geo2d::{Loop, Point2, Region};
use crate::geometry::cube;
use crate::operation::{Height, OpParams, OpType, SrcRef, seed_params};
use crate::schema::{Location, PatternKind};
use crate::setup_stock::StockSource;
use crate::stock::StockShape;
use crate::verify::ToolGeom;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A block 100 x 40 x 30. Setup1 cuts a strip 6 wide at its near edge down to Z10, with a copy 90 along Y-: the copy keeps a
/// wall of the uncut block behind Y-104. "Op" is in Setup2, which takes that stock.
fn strip() -> World {
    let w = crate::world::new_world();
    let mut h = History::default();
    let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("end mill");
    h.execute(&w, AddTool::new(&w, "Mill", mill).expect("tool"));
    h.execute(&w, ImportModel::from_mesh("part", cube(p(-50.0, -20.0, 0.0), p(50.0, 20.0, 30.0))));
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("Setup1"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 }, Location::default()).expect("stock"));
    let mut slot = seed_params(OpType::Slot.ordinal());
    let OpParams::Slot { a, b, width, top_z, bottom_z, stepdown, .. } = &mut slot else { panic!("a slot") };
    (*a, *b, *width) = (Point2::new(-70.0, -17.0), Point2::new(70.0, -17.0), 6.0);
    (*top_z, *bottom_z, *stepdown) = (Height::fixed(30.0), Height::fixed(10.0), 10.0);
    h.execute(&w, CreateOperation::new(&w, "Strip", "Mill", SrcRef::Stock, slot.clone()).expect("strip"));
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing: 90.0 };
    h.execute(&w, CreatePatternFolder::new(&w, &kind, Default::default(), &["Strip".to_owned()]).expect("folder"));
    h.execute(&w, GenerateOperation::new(&w, "Strip").expect("strip path"));
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("Setup2"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carry"));
    h.execute(&w, ActivateSetup::new(&w, Some("Setup2")).expect("activate"));
    h.execute(&w, CreateOperation::new(&w, "Op", "Mill", SrcRef::Stock, slot).expect("op"));
    w
}

/// The findings of one move with a cutter of radius `r` and a holder of radius 10 from 12 over the tip.
fn read(w: &World, r: f64, kind: MoveKind, from: Point3, to: Point3, plunges: bool) -> Vec<Warning> {
    let cuts = crate::rest::CutsThere::of(w, "Op", Some("Setup2")).expect("cuts");
    let tool = ToolGeom { radius: r, nose_radius: 0.0, flute_len: 8.0, shank_radius: r, shank_len: 4.0, holder_radius: 10.0, holder_len: 40.0 };
    let corners = [(-200.0, -200.0), (200.0, -200.0), (200.0, 200.0), (-200.0, 200.0)].map(|(x, y)| Point2::new(x, y));
    let region = Loop::new(corners.to_vec()).and_then(|l| Region::new(vec![l])).expect("region");
    let cx = VerifyContext { region: &region, tool: &tool, stock_top_z: 30.0, clearance_z: 55.0, gouge_tol: 0.01, z_tol: 1e-6, ..Default::default() };
    let uncut = [Uncut { solid: cube(p(-50.0, -20.0, 0.0), p(50.0, 20.0, 30.0)).facets.to_vec(), known: true, error: 0.0, behind: false }];
    let places = [(1, [0.0; 3])];
    let there = There { places: &places, unproved: Some(vec![[0.0, -90.0, 0.0]]), uncut: Ok(&uncut), cuts: Some(&cuts), plunges, rise: 0.0 };
    let mut warns = Vec::new();
    judge(&Toolpath { moves: vec![Move::new(kind, from, to, Some(500.0))], ..Toolpath::default() }, &cx, &[], &there, &mut warns);
    warns
}

#[test]
fn a_holder_a_little_in_the_wall_behind_a_cut_strip_holds_every_move() {
    let w = strip();
    // So much of the holder is in the wall, which starts at Y-104.
    let mut clear = Vec::new();
    for deep in [0.05, 0.15, 0.25, 0.35, 0.45] {
        let y = -114.0 + deep;
        for (what, r, kind, from, to, plunges) in [
            ("feed", 8.0, MoveKind::Feed, p(-30.0, y, 3.0), p(30.0, y, 3.0), false),
            ("rapid", 3.0, MoveKind::Rapid, p(-30.0, y, 3.0), p(30.0, y, 3.0), false),
            ("plunge", 8.0, MoveKind::Feed, p(0.0, y, 11.0), p(0.0, y, 3.0), true),
        ] {
            if read(&w, r, kind, from, to, plunges).is_empty() {
                clear.push(format!("{what} {deep}"));
            }
        }
    }
    assert!(clear.is_empty(), "no finding: {clear:?}");
    // Clear of the wall by 0.5 mm, the feed is not held by it.
    assert_eq!(read(&w, 3.0, MoveKind::Rapid, p(-30.0, -130.0, 3.0), p(30.0, -130.0, 3.0), false), Vec::new(), "far off");
}
