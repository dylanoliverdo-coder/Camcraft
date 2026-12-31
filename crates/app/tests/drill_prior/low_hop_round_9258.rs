//! #9258: the low hop of #9001 beside a round that no operation has cut yet. The mesh of a round has 32 flat sides inside the
//! true circle, and the middle of a side is 0.24 mm inside it at a diameter of 100 mm. A holder in that gap is in metal.
//! Provenance: our own synthetic fixtures; the gap is the sagitta of a regular polygon.

use camcraft_app::schema::Location;

use super::copies::{folder, held as copy_held};
use super::*;

/// The middle of a side of the mesh, and a corner of it.
const SIDE: f64 = 84.375;
const CORNER: f64 = 90.0;

/// Beside a round of radius `r`, with the tangent at `angle` degrees: the holder is `deep` mm in the true round.
fn beside(r: f64, angle: f64, deep: f64) -> [Hole; 2] {
    let (s, c) = angle.to_radians().sin_cos();
    let (q, l) = (r + 10.0 - deep, r + 11.0);
    [(q * c - l * s, q * s + l * c), (q * c + l * s, q * s - l * c)]
}

fn cylinder(diameter: f64) -> StockShape {
    StockShape::Cylinder { diameter, height: 30.0 }
}

/// Setup1 is active, and `shape` is its own stock.
fn own(shape: StockShape) -> Doc {
    let mut d = Doc::carrying(None, shape, Location::default());
    d.activate("Setup1");
    d
}

fn ahead(mut d: Doc) -> Doc {
    d.add("Ahead", "Mill", SrcRef::Stock, super::super::declared_over_9073::channel());
    d
}

/// Setup1 cut the round, far from the hop, and Setup2 takes it.
fn cut_before() -> Doc {
    let mut d = ahead(own(cylinder(100.0)));
    d.activate("Setup2");
    d
}

#[test]
fn a_holder_in_the_true_round_past_its_mesh_holds_the_post() {
    for deep in [0.05, 0.1, 0.2, 0.3, 0.5] {
        let at = beside(50.0, SIDE, deep);
        refused(&format!("own stock, {deep}"), own(cylinder(100.0)), at);
        refused(&format!("from Setup1, no cut there, {deep}"), round(), at);
        refused(&format!("from Setup1, a cut there, {deep}"), cut_before(), at);
        refused(&format!("a box declared inside the round, {deep}"), declaring(round(), full(60.0, 60.0, 30.0)), at);
    }
}

/// The gap grows with the round: 0.72 mm at 300 mm.
#[test]
fn a_holder_in_a_large_round_past_its_mesh_holds_the_post() {
    for deep in [0.1, 0.5, 0.7] {
        refused(&format!("300 mm, {deep}"), own(cylinder(300.0)), beside(150.0, SIDE, deep));
    }
    posts("300 mm, clear", own(cylinder(300.0)), beside(150.0, SIDE, -0.3));
}

#[test]
fn a_holder_clear_of_the_true_round_posts() {
    let at = beside(50.0, SIDE, -0.3);
    posts("own stock", own(cylinder(100.0)), at);
    posts("from Setup1, no cut there", round(), at);
    posts("from Setup1, a cut there", cut_before(), at);
    posts("own stock, a corner of the mesh", own(cylinder(100.0)), beside(50.0, CORNER, -0.3));
}

/// With an operation ahead the grid of what it left answers after the solid.
#[test]
fn an_operation_ahead_hides_no_strike_in_the_round() {
    for deep in [0.1, 0.2, 0.5] {
        refused(&format!("{deep}"), ahead(own(cylinder(100.0))), beside(50.0, SIDE, deep));
    }
    posts("clear", ahead(own(cylinder(100.0))), beside(50.0, SIDE, -0.3));
}

/// The gap is sideways only: the flat top of the round is where its mesh has it.
#[test]
fn a_holder_over_the_flat_top_of_the_round_posts() {
    for (z, clear) in [(18.1, true), (17.9, false)] {
        let mut d = own(cylinder(100.0));
        let (warns, _, posted) = hop_from(&mut d, beside(50.0, SIDE, 5.0), z, 55.0);
        assert_eq!(warns.is_empty(), clear, "Z{z}: {warns:?}");
        assert_eq!(posted.is_ok(), clear, "Z{z}: {posted:?}");
    }
}

/// Setup2 declares a block 20 mm higher than the one it takes, and an operation ahead cuts it far from the hop: the higher
/// block still stands (#9259).
#[test]
fn a_cut_ahead_proves_no_air_in_a_block_declared_higher() {
    let higher = || ahead(Doc::new(10.0, Some(full(100.0, 40.0, 30.0))));
    refused("the holder is in the declared block", higher(), [(-61.0, 29.5), (61.0, 29.5)]);
    posts("the holder is clear of it", higher(), [(-61.0, 30.5), (61.0, 30.5)]);
}

/// A box has no such gap.
#[test]
fn a_box_reads_as_before() {
    let square = || own(full(100.0, 100.0, 30.0));
    refused("0.1 mm in the box", square(), beside(50.0, CORNER, 0.1));
    posts("0.1 mm clear of it", square(), beside(50.0, CORNER, -0.1));
}

/// Copy 1 is 5 mm clear of the round. Copy 2 is 0.1 mm in it, or 0.3 mm clear of it.
#[test]
fn a_copy_in_the_true_round_holds_the_post() {
    let (s, c) = SIDE.to_radians().sin_cos();
    let copy = |by: f64| copy_held(&folder(own(cylinder(100.0)), beside(50.0, SIDE, -5.0), (-by * c, -by * s), None));
    assert!(copy(5.1), "copy 2 is in the round");
    assert!(!copy(4.7), "copy 2 is clear");
}

/// Two rounds 100.2 mm apart do not meet, but the wider solids round them do. Copy 2 has a round of its own, and copy 1 goes
/// through it: 2 mm clear of the first round, the holder reaches 12 mm past the gap.
#[test]
fn two_rounds_that_only_the_wider_solids_join_are_two_blocks() {
    assert!(copy_held(&folder(own(cylinder(100.0)), front(-2.0), (0.0, 100.2), None)));
    assert!(!copy_held(&folder(own(cylinder(100.0)), front(-2.0), (0.0, 200.0), None)), "far from each other");
}

/// A round that lies along X, with the middle of a side of its mesh at the front. The shadow of #9350 reads the wider solid, so
/// its widest line is the one of the true round. The holder starts 2 mm under that line.
#[test]
fn a_round_that_lies_is_read_to_its_true_front() {
    let (s, c) = ((CORNER - SIDE).to_radians() * 0.5).sin_cos();
    let lying = |r: f64| {
        let rot = [c + s, c - s, c + s, c - s].map(|v| v * 0.5);
        let mut d = Doc::carrying(None, StockShape::Cylinder { diameter: 2.0 * r, height: 100.0 }, Location { pos: Point3::new(-50.0, 0.0, 26.0), rot });
        d.activate("Setup1");
        d
    };
    let along = |r: f64, deep: f64| [(-61.0, r + 10.0 - deep), (61.0, r + 10.0 - deep)];
    for r in [50.0, 150.0] {
        for deep in [0.05, 0.1, 0.2] {
            is_refused(&format!("radius {r}, {deep}"), hop_from(&mut lying(r), along(r, deep), 12.0, 200.0));
        }
        let (warns, _, posted) = hop_from(&mut lying(r), along(r, -0.3), 12.0, 200.0);
        assert!(warns.is_empty() && posted.is_ok(), "radius {r}, clear: {warns:?} {posted:?}");
    }
}

/// A 3+2 plane that sees the round from its side, with the middle of a side of the mesh on top. The disc is past the end of
/// the round, and its holder reaches over that end: the gap points up here, so the true top is over the top of the mesh.
#[test]
fn a_round_that_lies_in_a_tilted_plane_is_read_to_its_true_top() {
    let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0; 3] };
    let past_the_end = lean.frame().expect("frame").to_local(Point3::new(0.0, 0.0, -8.0));
    let half = (CORNER - SIDE).to_radians() * 0.5;
    let turned = Location { rot: [0.0, 0.0, half.sin(), half.cos()], ..Location::default() };
    let hops_named = |holder: f64| {
        let mut d = Doc::carrying(None, cylinder(100.0), turned);
        d.activate("Setup1");
        let mut params = disc_at(past_the_end.x, past_the_end.y);
        if let OpParams::Circular { tilt, retract_z, .. } = &mut params {
            (*tilt, *retract_z) = (Some(lean), Some(Height::fixed(holder - 12.0)));
        }
        d.add("Disc", "Short", SrcRef::Stock, params);
        let warns = d.verdict().1;
        [10, 20, 30].map(|at| warns.contains(&Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 }))
    };
    assert_eq!(hops_named(49.9), [true; 3], "0.1 mm under the true top");
    assert_eq!(hops_named(50.1), [false; 3], "0.1 mm over it");
}
