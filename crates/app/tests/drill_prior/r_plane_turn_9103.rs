//! #9103: a drill beside the stock in a setup turned 30 degrees about Z.
//! The turned prior grid holds no source cell under a hole that stands in
//! air beside the block, and its "no stock" sentinel reached the R-plane
//! law as a top: the law refused the hole with "stock top Z -inf", advice
//! that cannot help. The hole in air must generate; a hole over standing
//! stock must still refuse with the real top.
//!
//! Provenance: the job of the issue (its own numbers: the 100 x 40 x 30
//! block, the hole at (-37.981, 5.785), the R plane at Z12); our own
//! synthetic fixture; no vendor material.
//!
//! Gate map (#9103): covers app::operation (drill_top, drill_prior,
//! drill_reach). Lane shape: runs in seconds.

use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::links::Links;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use flecs_ecs::prelude::World;

/// The R plane of the issue's drill: Z12 over a block whose top is Z30.
const R_PLANE: f64 = 12.0;

/// The issue's hole, beside the block in the turned setup.
fn beside() -> Point2 {
    Point2::new(-37.981, 5.785)
}

fn slot(y: f64, width: f64, bottom: f64) -> OpParams {
    OpParams::Slot {
        links: Links::PLANAR,
        a: Point2::new(-30.0, y),
        b: Point2::new(30.0, y),
        width,
        stock_to_leave: 0.0,
        clearance_z: Height::fixed(55.0),
        retract_z: None,
        top_z: Height::fixed(30.0),
        bottom_z: Height::fixed(bottom),
        stepdown: 4.0,
        stepover: 2.4,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        extend_start: 0.0,
        extend_end: 0.0,
        floor_radius: 0.0,
        picks: Default::default(),
    }
}

fn drill_at(xy: Point2) -> OpParams {
    let hole = Hole { xy, radius: 2.0, entry_z: R_PLANE, floor_z: 2.0, through: false, stepped: false };
    OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(35.0),
        retract_z: None,
        top_z: Height::fixed(R_PLANE),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![hole],
        cross: vec![],
        picks: Default::default(),
        deep_peck: None,
    }
}

/// The issue's job: the 100 x 40 x 30 block in Setup1 with the opening cut
/// through it, Setup2 taking the stock turned by `turn`, and one drill at
/// `xy` with its R plane at Z12. Returns the world and the command history
/// with "D1" created but not generated.
fn turned_job(turn: [f64; 3], xy: Point2) -> (World, History) {
    let world: World = camcraft_app::world::new_world();
    let mut history = History::default();
    let stock = StockShape::Box { dx: 100.0, dy: 40.0, dz: 30.0 };
    history.execute(&world, SetStock::new(&world, stock, Default::default()).expect("stock"));
    let mill: Tool = catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog");
    let drill_t: Tool = catalog().into_iter().find(|(n, _)| *n == "DR-0400").map(|(_, t)| t).expect("catalog");
    let long = Tool { flute_len: 35.0, shank_d: 6.0, shank_len: 30.0, ..mill };
    history.execute(&world, AddTool::new(&world, "Long", long).expect("tool"));
    history.execute(&world, AddTool::new(&world, "DR-0400", drill_t).expect("tool"));
    // The part is the finished boss, smaller than the 100 x 40 stock: a
    // raw block with a milled shape is the normal job. The boss keeps the
    // stored-hole law (#6853, the motion crate's stored_solid) off the
    // Done 2 hole: that law judges the part model over the entry and
    // refuses with its own message before the R-plane law runs, and a
    // full-size part would cover the hole. The part is as high as the
    // block, so a turn about Z keeps it at Z 0 to 30 (the #9000 fixture's
    // own note).
    history.execute(
        &world,
        ImportModel::from_mesh("part", cube(Point3::new(-30.0, -10.0, 0.0), Point3::new(30.0, 10.0, 30.0))),
    );
    history.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    history.execute(
        &world,
        CreateOperation::new(&world, "Opening", "Long", SrcRef::Stock, slot(0.0, 26.0, -1.0)).expect("create Opening"),
    );
    history.execute(&world, GenerateOperation::new(&world, "Opening").expect("generate Opening"));
    let mut turned = History::default();
    turned.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    turned.execute(&world, AlignPartToSetup::angles(&world, "Setup2", turn).expect("turn"));
    history.execute(&world, CreateOperation::new(&world, "D1", "DR-0400", SrcRef::Stock, drill_at(xy)).expect("create D1"));
    (world, history)
}

/// Done means 1 of #9103: the hole beside the block generates through
/// Generate in the setup turned 30 degrees. On the baseline this fails
/// with the issue's own refusal: "R plane Z 12.000 is below the stock top
/// Z -inf over the hole at (-37.981, 5.785)". The post step is not part
/// of this pin: the issue's Done means is Generate-level, and the
/// fixture's opening cuts 1 mm below the part bottom, which the post-time
/// gouge check flags on the Opening op - a fixture artifact, not this
/// law.
#[test]
fn a_hole_beside_the_block_in_a_setup_turned_30_generates() {
    let (world, mut h) = turned_job([0.0, 0.0, 30.0], beside());
    super::generate(&world, &mut h, "D1").unwrap_or_else(|e| panic!("the hole beside the block generates in the turned setup: {e}"));
}

/// Done means 2 of #9103: a hole over standing stock in the turned setup
/// is still refused by the R-plane law, and the refusal names the real
/// top - the stock's Z 30 wall - never "-inf". The hole stands over
/// standing stock beside the opening: in the block's own frame it reads
/// (8.5, 14.72), on standing stock. The part boss is smaller than the
/// stock there, so the stored-hole law (#6853) passes and this law is
/// the one that refuses.
#[test]
fn the_same_hole_over_standing_stock_in_a_turned_setup_is_refused_with_the_real_top() {
    let (world, mut h) = turned_job([0.0, 0.0, 30.0], Point2::new(0.0, 17.0));
    let e = super::generate(&world, &mut h, "D1").expect_err("the hole over standing stock is refused");
    assert!(e.contains("R plane Z 12.000"), "{e}");
    assert!(e.contains("stock top Z 30.000"), "{e}");
    assert!(!e.contains("-inf"), "{e}");
}