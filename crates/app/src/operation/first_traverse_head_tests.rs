//! Pins of [`super::judge`]: each source of the metal is read alone, for the upright
//! traverse and for the turn (#9727). The job is case 2 of the issue: a plane on the
//! front face with its origin at Z40, a start 3 mm off the face at Z20, and a clearance
//! of 43 mm.
//! Provenance: our own synthetic block.

use super::*;
use crate::commands::{AddTool, CreateOperation, History, LoadMachine, SetStock};
use crate::geometry::{cube, cylinder};
use crate::operation::{OpFrame, OpType, SrcRef, Tilt, seed::seed_params};

const CLEARANCE: f64 = 43.0;

/// One operation at A90 on the machine whose head tilts, with a 16 mm end mill.
fn world() -> World {
    let world = crate::world::new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Tilt-head 5-axis").expect("machine"));
    // An operation needs a stock. The tests hand the metal to the law themselves.
    let block = crate::stock::StockShape::Box { dx: 60.0, dy: 40.0, dz: 40.0 };
    h.execute(&world, SetStock::new(&world, block, Default::default()).expect("stock"));
    let mill = crate::tools::catalog().into_iter().map(|(_, t)| t).find(|t| t.kind == crate::tools::ToolKind::EndMill).expect("a flat end mill");
    let mill = crate::tools::Tool { diameter: 16.0, flute_len: 40.0, shank_d: 16.0, shank_len: 20.0, holder_d: 40.0, holder_len: 60.0, ..mill };
    h.execute(&world, AddTool::new(&world, "EM16", mill).expect("tool"));
    let mut params = seed_params(OpType::Slot.ordinal());
    let OpParams::Slot { tilt, width, .. } = &mut params else { unreachable!("the slot params") };
    *width = 16.0;
    *tilt = Some(Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0, -20.0, 40.0] });
    h.execute(&world, CreateOperation::new(&world, "P", "EM16", SrcRef::Stock, params).expect("create"));
    world
}

/// The findings of the law where only `metal` stands.
fn found(world: &World, metal: &Metal<'_>) -> Vec<Warning> {
    let op = crate::model::operation_of(world, &crate::model::find_by_name(world, "P").expect("op")).expect("operation");
    let frame = OpFrame::of(&op).checked_frame().expect("frame").expect("a tilt");
    let start = Point3::new(0.0, -23.0, 20.0);
    let mut warns = Vec::new();
    judge((world, &op), &Toolpath::new(vec![rapid(start, start)]), &frame, CLEARANCE, metal, &[], &mut warns);
    warns
}

const NONE: Metal<'static> = Metal { stock: None, stock_box: None, part: &[], round: None, standing: &[], blocks: &[] };

#[test]
fn each_source_of_the_metal_is_read_for_the_traverse_and_for_the_turn() {
    let world = world();
    assert_eq!(found(&world, &NONE), vec![], "no metal");
    // The top at Z40 is under the upright tool, and its edge is in the way of the turn.
    // The top at Z50 is over the clearance height.
    for top in [40.0, 50.0] {
        let (lo, hi) = (Point3::new(-30.0, -20.0, 0.0), Point3::new(30.0, 20.0, top));
        let mesh = cube(lo, hi).facets;
        let corners = [lo, hi];
        let blocks = [corners.to_vec()];
        // A round of the same height that has the edge at X0 Y-20.
        let moved = |p: Point3| Point3::new(p.x, p.y + 5.0, p.z);
        let bar: Vec<Triangle> = cylinder(50.0, top, 64).facets.iter().map(|t| Triangle::new(moved(t.a), moved(t.b), moved(t.c))).collect();
        let round = RoundBar::of(&bar);
        assert!(round.is_some(), "a declared round");
        let rows = [
            ("the stock mesh", Metal { stock: Some(&mesh), ..NONE }),
            ("the box of the stock", Metal { stock_box: Some((lo, hi)), ..NONE }),
            ("the part", Metal { part: &mesh, ..NONE }),
            ("the true round", Metal { round, ..NONE }),
            ("the standing stock", Metal { standing: &corners, ..NONE }),
            ("another block", Metal { blocks: &blocks, ..NONE }),
        ];
        for (what, metal) in rows {
            let held = found(&world, &metal);
            let low = held.iter().any(|w| matches!(w, Warning::FirstTraverseLow { fixture: false, top_mm, .. } if (top_mm - top).abs() < 1e-6));
            assert_eq!(low, top > CLEARANCE, "{what} to Z{top}: {held:?}");
            assert!(held.iter().any(|w| matches!(w, Warning::HeadTurnHit { at: 0, fixture: false, .. })), "{what} to Z{top}: {held:?}");
        }
    }
}
