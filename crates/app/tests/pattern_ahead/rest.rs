//! #9212 for the rest area that is read from the previous operations: what one
//! copy has not cleared is cut at each copy. Provenance: our own tests.

use super::*;
use camcraft_app::machining2d::{PocketStrategy, RestParams, RestSource};
use camcraft_app::operation::{FeatureSel, GeoSel};
use camcraft_app::recognize;
use pocket_support::{block_with_pocket, rounded_rect};

const FLOOR: f64 = 16.0;

/// A block of 40 x 40 with a pocket of 30 x 30, corners of 3 mm, 4 mm deep.
fn square() -> Mesh {
    block_with_pocket(20.0, 20.0, &rounded_rect(15.0, 15.0, 3.0, 16), FLOOR, TOP)
}

/// A room of 29 mm about `x`, cut with the 10 mm mill.
fn room(x: f64) -> Op {
    let mut o = mill(OpType::Circular, TOP, FLOOR, false);
    if let OpParams::Circular { center, radius, stepover, .. } = &mut o.p {
        (*center, *radius, *stepover) = (Point2::new(x, 0.0), 14.5, 4.0);
    }
    Op { tool: cat("EM-1000-4FL"), ..o }
}

/// The corners of the pocket with a mill of 4 mm: what the operations ahead left.
fn corners(world: &World) -> Op {
    let mut p = seed_params(OpType::Pocket.ordinal());
    let OpParams::Pocket { rest, stepover, stock_to_leave, clearance_z, retract_z, top_z, bottom_z, stepdown, strategy, .. } = &mut p else { panic!("a pocket") };
    *rest = Some(RestParams { source: RestSource::PreviousOperations, previous_tool_diameter: 0.0, previous_corner_radius: 0.0, previous_stock_to_leave: 0.0, allowance: 0.0 });
    (*stepover, *stock_to_leave, *stepdown, *strategy) = (1.5, 0.0, 2.0, PocketStrategy::Waterline);
    (*clearance_z, *retract_z, *top_z, *bottom_z) = (Height::fixed(35.0), Some(Height::fixed(TOP + 2.0)), Height::fixed(TOP), Height::fixed(FLOOR));
    let floor = recognize::pockets_of(world, "part").expect("read").into_iter().next().expect("the pocket").floor;
    Op { src: SrcRef::Selection(vec![GeoSel { entity: "part".into(), feature: FeatureSel::Face(floor) }]), ..op("EM-0400-2FL", p) }
}

fn cuts(p: &Toolpath) -> f64 {
    p.moves.iter().filter(|m| m.feed.is_some()).map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y)).sum()
}

#[test]
fn the_rest_is_what_stands_at_any_copy() {
    // The room at the first place only: copy 2 has the whole pocket, so all of it is cut.
    let (w, mut h) = world(BLOCK, square());
    let o = corners(&w);
    add(&w, &mut h, AHEAD, &room(0.0)).expect("the room");
    let alone = add(&w, &mut h, OP, &o).expect("the corners");
    folder(&w, &mut h, &ROW, &[OP]);
    assert_eq!(status(&w, OP), OpStatus::Stale);
    let whole = generate(&w, &mut h, OP).expect("the whole pocket");
    assert!(cuts(&whole) > 1.5 * cuts(&alone), "{} for {}", cuts(&whole), cuts(&alone));
    let seen = read(TOP, None, &whole, 2.0);
    assert!(seen.rapid < 0.05 && seen.side <= 2.0 + 1e-6, "{seen:?}");

    // On one plate each place has a room of its own.
    let (w, mut h) = world(PLATE, square());
    add(&w, &mut h, AHEAD, &room(0.0)).expect("the first room");
    add(&w, &mut h, "A2", &room(APART)).expect("the second room");
    let alone = add(&w, &mut h, OP, &o).expect("the corners");
    folder(&w, &mut h, &ROW, &[OP]);
    assert_eq!(status(&w, OP), OpStatus::Stale);
    assert_eq!(generate(&w, &mut h, OP).expect("the corners").moves, alone.moves);
    post(&w).expect("it posts");
}
