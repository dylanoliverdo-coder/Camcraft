//! #9887: a skin thinner than a cell between a cut and the side of the blank is metal
//! after a small turn, and a rapid through it does not post.
//!
//! #10215: the same skin where the slot is not parallel to the side.
//!
//! Provenance: the app job of the review of #9824, from #9887; no vendor material.
//!
//! Gate map (#9887, #10215): covers `stock_sim::side_feature` and `stock_sim::side_cross_geom`
//! (the walls of the blank), and `operation::rapid_stack`.

use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{self, Height, OpParams, OpType, SrcRef};
use camcraft_app::posting;
use camcraft_app::setup_turn::TurnPivot;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

fn cat_tool(name: &str) -> Tool {
    let base = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog");
    Tool { flute_len: 50.0, shank_len: 30.0, holder_d: base.diameter, holder_len: 25.0, ..base }
}

/// A slot of width 80 from Z20 to Z10, `slant` degrees off Y: it takes all of the top of
/// the blank but a skin of `skin` mm at X40, Y0. With no skin and a slant, the slot is 84
/// wide and goes past both sides at each place.
fn clear(skin: f64, slant: f64) -> OpParams {
    let mut p = operation::seed_params(OpType::Slot.ordinal());
    let OpParams::Slot { a, b, width, clearance_z, retract_z, top_z, bottom_z, floor_radius, stepdown, stepover, feed, plunge_feed, .. } = &mut p else {
        panic!("slot seed");
    };
    let off = 45.0 * slant.to_radians().tan();
    (*a, *b) = (Point2::new(-skin - off, -45.0), Point2::new(-skin + off, 45.0));
    *width = if skin == 0.0 && slant != 0.0 { 84.0 } else { 80.0 };
    (*clearance_z, *retract_z) = (Height::fixed(40.0), Some(Height::fixed(30.0)));
    (*top_z, *bottom_z, *floor_radius) = (Height::fixed(20.0), Height::fixed(10.0), 0.0);
    (*stepdown, *stepover, *feed, *plunge_feed) = (20.0, 3.0, 1200.0, 600.0);
    p
}

/// Two holes past the blank: the hop between them is at Z15, from X-60 to X60.
fn hop(y: f64) -> OpParams {
    let hole = |x: f64| Hole { xy: Point2::new(x, y), radius: 3.0, entry_z: 14.0, floor_z: 12.0, through: false, stepped: false };
    let mut p = operation::seed_params(OpType::Drill.ordinal());
    let OpParams::Drill { clearance_z, retract_z, top_z, holes, .. } = &mut p else {
        panic!("drill seed");
    };
    (*clearance_z, *retract_z, *top_z) = (Height::fixed(50.0), Some(Height::fixed(15.0)), Height::fixed(15.0));
    *holes = vec![hole(-60.0), hole(60.0)];
    p
}

/// The blank of 80 x 80 x 20 mm with the slot, then a turn of `deg` about Z.
fn job(skin: f64, slant: f64, deg: f64) -> World {
    let w = new_world();
    let mut h = History::default();
    h.execute(&w, ImportModel::from_mesh("part", cube(Point3::new(-4.0, -4.0, 0.0), Point3::new(4.0, 4.0, 4.0))));
    h.execute(&w, CreateSetup::new(&w, Some("Setup1"), None).expect("s1"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 80.0, dy: 80.0, dz: 20.0 }, Default::default()).expect("stock"));
    h.execute(&w, AddTool::new(&w, "Mill12", cat_tool("EM-1200-2FL")).expect("mill"));
    h.execute(&w, AddTool::new(&w, "ThinDrill", cat_tool("DR-0600")).expect("drill"));
    h.execute(&w, CreateOperation::new(&w, "Clear", "Mill12", SrcRef::Stock, clear(skin, slant)).expect("create"));
    h.execute(&w, GenerateOperation::new(&w, "Clear").expect("gen"));
    h.execute(&w, CreateSetup::new(&w, Some("Setup2"), Some("Setup1")).expect("s2"));
    h.execute(&w, AlignPartToSetup::turn(&w, "Setup2", [0.0, 0.0, deg], TurnPivot::WcsOrigin).expect("turn"));
    for (i, y) in [-20.0, 0.0, 20.0].into_iter().enumerate() {
        let name = format!("D{i}");
        h.execute(&w, CreateOperation::new(&w, &name, "ThinDrill", SrcRef::Entity("part".into()), hop(y)).expect("create"));
        h.execute(&w, GenerateOperation::new(&w, &name).expect("gen"));
    }
    w
}

/// The warnings of each hop, and the post.
fn read(w: &World) -> (Vec<Vec<Warning>>, Result<(), String>) {
    let warns = (0..3).map(|i| model::toolpath_of(w, &model::find_by_name(w, &format!("D{i}")).expect("op")).expect("path").warnings.clone()).collect();
    (warns, posting::post_setup_unwritten(w).map(|_| ()).map_err(|e| format!("{e:?}")))
}

/// Row 2 of #9887: 0.04 mm of skin at the side of the blank, 10 mm tall, after 0.02
/// degrees about Z. On `main` each hop went through it and posted.
#[test]
fn a_hop_through_a_thin_skin_at_the_side_of_the_blank_is_held() {
    let (warns, post) = read(&job(0.04, 0.0, 0.02));
    for (i, w) in warns.iter().enumerate() {
        assert!(w.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), "hop {i} goes through the skin with {w:?}");
    }
    assert!(post.is_err(), "the program posts");
}

/// The control: with no skin the same hops are clear, and the program posts.
#[test]
fn the_same_hops_with_no_skin_post() {
    for deg in [0.02, 5.0] {
        let (warns, post) = read(&job(0.0, 0.0, deg));
        assert!(warns.iter().all(Vec::is_empty), "{deg} degrees: {warns:?}");
        assert!(post.is_ok(), "{deg} degrees: {post:?}");
    }
}

/// #10215: the slot is turned by a small angle, to each side. `skin` is the width at Y0.
/// The first seven rows posted before the repair. The others are the angles of the issue:
/// there a part of the skin met a column, and that held the hops.
#[test]
fn a_hop_through_a_skin_that_is_not_parallel_to_the_side_is_held() {
    let posted = [(0.01, 0.0001), (0.01, -0.0001), (0.01, 0.001), (0.02, 0.01), (0.02, 0.02), (0.03, 0.02), (0.04, 0.05)];
    let issue = [0.0001, 0.01, 0.1, 1.0].into_iter().flat_map(|slant| [(0.04, slant), (0.04, -slant)]);
    for (skin, slant) in posted.into_iter().chain(issue) {
        let (warns, post) = read(&job(skin, slant, 0.02));
        for (i, w) in warns.iter().enumerate() {
            assert!(w.iter().any(|w| matches!(w, Warning::RapidInStock { .. })), "{skin} mm at {slant} degrees: hop {i} goes through the skin with {w:?}");
        }
        assert!(post.is_err(), "{skin} mm at {slant} degrees: the program posts");
    }
}

/// The control of #10215: the same slants with no skin post.
#[test]
fn the_same_hops_after_a_slanted_slot_with_no_skin_post() {
    for slant in [0.0001, 0.01, 0.05, 0.1, 1.0, -0.0001, -0.01, -0.1, -1.0] {
        let (warns, post) = read(&job(0.0, slant, 0.02));
        assert!(warns.iter().all(Vec::is_empty), "{slant} degrees: {warns:?}");
        assert!(post.is_ok(), "{slant} degrees: {post:?}");
    }
}
