//! #6545 SHOULD-FIX 1-2 pin: the gouge cell a carry keeps holds the range
//! the carry judged, and a later new-block transition folds into it but
//! does not widen it - a widened range names an op that cut after the turn.
//! Provenance: our own plate fixture and the side-on carry (#874).

use super::snapshot_credits::{first_setup, generate, start_second, tool, FACE_TOOL, SIDE_ON};
use super::{add, drill_op, plate, World};
use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateSetup, SetSetupStockSource, SetStock,
};
use camcraft_app::geometry::Point3;
use camcraft_app::operation::{Height, OpParams};
use camcraft_app::posting::sim_clause;
use camcraft_app::schema::Location;
use camcraft_app::setup_align::parts_facets_in;
use camcraft_app::setup_relative::carry_point;
use camcraft_app::setup_stock::{self, StockSource};
use camcraft_app::stock::StockShape;

/// A blind drill to `floor`: the verdict convicts the columns it cuts.
fn blind_drill(at: (f64, f64), floor: f64) -> OpParams {
    let mut params = drill_op(at, false, Some(floor));
    if let OpParams::Drill { holes, .. } = &mut params {
        holes[0].floor_z = floor;
    }
    params
}

/// The part's highest facet z in `setup`'s frame.
fn top_in(world: &World, setup: &str) -> f64 {
    parts_facets_in(world, Some(setup)).iter()
        .flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(f64::NEG_INFINITY, f64::max)
}

#[test]
fn the_new_block_keeps_the_carried_cell_judged_range() {
    let (world, mut h) = first_setup(plate(false));
    add(&world, &mut h, "DrillBefore", blind_drill((10.0, -12.0), 5.0));
    start_second(&world, &mut h, [SIDE_ON, 0.0, 0.0], StockSource::FromPrevious);
    // The side-on turn maps the convicted cell (10, -12, 5) into Setup2.
    // DrillAfter cuts that column 2 mm below the mapped point - a shallower
    // gouge than the carried cell (it does not take the cell over even at
    // 4 mm), so the carried cell is not replaced and keeps the judged
    // range 0..1. The 2 mm is not free: the convicted point stands 0.39 mm
    // off the drill axis, and the side-on turn maps that offset into Z, so
    // the mapped cell sits below the drill's mapped point - a 0.3 mm-deep
    // drill stops above it, and the widening this pin refuses would then
    // stay unobservable.
    let at = carry_point(&world, "Setup1", "Setup2", Point3::new(10.0, -12.0, 5.0)).expect("the mapped cell");
    let top = top_in(&world, "Setup2");
    let mut after = blind_drill((at.x, at.y), at.z - 2.0);
    if let OpParams::Drill { holes, top_z, clearance_z, .. } = &mut after {
        holes[0].entry_z = top;
        // Stood on its edge, the raw block's turned face stands at Z 37.5
        // above the mapped hole: the R plane must clear that stock top or
        // the rapid down to it crosses uncut stock.
        *top_z = Height::fixed(40.0);
        *clearance_z = Height::fixed(50.0);
    }
    generate(&world, &mut h, "DrillAfter", "DR-0550", after);
    // Setup3 takes its own block in a different hold: the new-block
    // transition judges the carried block (DrillBefore and DrillAfter) and
    // folds the verdict into the carried cell - it does not widen its range.
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup2")).expect("Setup3"));
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup3", [0.0, 0.0, 0.0]).expect("align Setup3"));
    h.execute(&world, SetSetupStockSource::new(&world, "Setup3", StockSource::Own).expect("own block"));
    // The shallow block of the fixture: the face at the part top removes a
    // few millimetres, the depth the side-on face tests already prove.
    let loc = Location { pos: Point3::new(0.0, 0.0, -2.0), ..Default::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 22.0 }, loc).expect("block"));
    assert_eq!(setup_stock::effective(&world, "Setup3"), Some(StockSource::Own));
    assert!(!setup_stock::same_hold(&world, "Setup2", "Setup3"));
    let top3 = top_in(&world, "Setup3");
    h.execute(&world, AddTool::new(&world, FACE_TOOL, tool(FACE_TOOL)).expect("end mill"));
    let face = OpParams::Face {
        floor_stock: 0.0,
        holes: Default::default(),
        tilt: None,
        blend_turns: false,
        blend_radius: None,
        stepover: 3.0,
        clearance_z: Height::fixed(top3 + 30.0),
        cut_z: Height::fixed(top3),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    generate(&world, &mut h, "FaceEnd", FACE_TOOL, face);
    let problem = sim_clause(&world).problem.expect("the carried gouge blocks the post");
    println!("{problem}");
    assert!(problem.contains("DrillBefore (setup Setup1)"), "the op that cut before the turn is named: {problem}");
    assert!(!problem.contains("DrillAfter"), "the op that cut after the turn is not named: {problem}");
}