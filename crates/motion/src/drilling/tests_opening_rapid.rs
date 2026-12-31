//! #9651: the drill chain always opens with a rapid over the first hole,
//! whatever the clearance plane says about the R plane.
//!
//! The chain is seeded on the first hole at `clearance.max(r_z)`. With the
//! clearance at or below R the seed already sits on the R plane, the
//! generator's own rapid to the R plane is a zero-length move the builder
//! drops, and the first recorded motion would be the hole's cut - a feed
//! out of the tool-change position in the posted program. The chain is
//! seeded with [`PathBuilder::approached`](crate::cl::PathBuilder::approached),
//! so a zero-length rapid at the seed is stated ahead of the first cut
//! (#690's posted-program law, which [`crate::cl`] already states for the
//! other clearance-seeded generators).
//!
//! With the clearance over R the generator's own rapid has real length,
//! the approach law states nothing, and the chain is what it always was.
//!
//! Provenance: #690's posted-program law and #9651's report; our own
//! builder design.

use super::tests::drill_tool;
use super::*;
use crate::cl::{DeepPeck, MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::geometry::Point3;
use crate::tools::Tool;

const R_PLANE: f64 = 5.0;
const FLOOR: f64 = -20.0;

fn hole_at(x: f64) -> Hole {
    Hole { xy: Point2::new(x, 5.0), radius: 3.0, entry_z: 0.0, floor_z: FLOOR, through: false, stepped: false }
}

fn dp() -> DeepPeck {
    DeepPeck {
        decrement: 0.0,
        min_peck: 0.0,
        chip_break_depth: 0.0,
        chip_break_retract: 0.0,
        advance_stop: 1.0,
        start_depth: 0.0,
        preposition_feed: None,
    }
}

fn params<'a>(
    tool: &'a Tool,
    holes: &'a [Hole],
    cycle: CycleChoice,
    peck: f64,
    deep: Option<DeepPeck>,
    clearance_z: f64,
) -> CycleParams<'a> {
    CycleParams {
        material_top: &[],
        through_clear: THROUGH_CLEAR,
        break_through_from: BreakThroughFrom::default(),
        clearance_z,
        r_z: R_PLANE,
        hop_z: None,
        bottom_z: None,
        cycle,
        peck,
        dwell: 0.0,
        feed: 300.0,
        plunge_feed: 100.0,
        tool,
        holes,
        deep,
    }
}

/// The opening rapid of a chain seeded at or below the R plane: zero
/// length, at the seed, over the first hole.
fn assert_opens_with_a_rapid_over_the_first_hole(t: &Toolpath) {
    assert_eq!(
        t.moves[0].kind,
        MoveKind::Rapid,
        "#9651: the first recorded motion of the drill chain must be a rapid over the \
         first hole, never a feed out of the tool-change position; got {:?}",
        t.moves[0].kind
    );
    let seed = Point3::new(10.0, 5.0, R_PLANE);
    assert_eq!(
        (t.moves[0].from, t.moves[0].to),
        (seed, seed),
        "the opening rapid states the seed over the first hole at the R plane"
    );
}

#[test]
fn a_deep_hole_with_the_clearance_at_r_opens_with_a_rapid() {
    let tool = drill_tool(6.0);
    let hs = [hole_at(10.0)];
    let t = drill(&params(&tool, &hs, CycleChoice::Deep, 4.0, Some(dp()), R_PLANE)).expect("a usable chain");
    assert_opens_with_a_rapid_over_the_first_hole(&t);
    assert!(t.is_chained() && t.all_finite());
    assert_eq!(t.cycles.len(), 1);
}

#[test]
fn a_deep_hole_with_the_clearance_below_r_opens_with_a_rapid() {
    let tool = drill_tool(6.0);
    let hs = [hole_at(10.0)];
    let t = drill(&params(&tool, &hs, CycleChoice::Deep, 4.0, Some(dp()), 1.0)).expect("a usable chain");
    assert_opens_with_a_rapid_over_the_first_hole(&t);
}

#[test]
fn the_deep_group_without_the_chain_opens_with_a_rapid_too() {
    // CycleChoice::Deep with no group: the peck loop of `cycle.rs`.
    let tool = drill_tool(6.0);
    let hs = [hole_at(10.0)];
    let t = drill(&params(&tool, &hs, CycleChoice::Deep, 4.0, None, R_PLANE)).expect("a usable chain");
    assert_opens_with_a_rapid_over_the_first_hole(&t);
}

#[test]
fn a_plain_drill_with_the_clearance_at_r_opens_with_a_rapid() {
    let tool = drill_tool(6.0);
    let hs = [hole_at(10.0)];
    let t = drill(&params(&tool, &hs, CycleChoice::Drill, 0.0, None, R_PLANE)).expect("a usable chain");
    assert_opens_with_a_rapid_over_the_first_hole(&t);
    assert_eq!(t.moves[1].kind, MoveKind::Plunge, "the cut follows the opening rapid");
}

#[test]
fn a_peck_cycle_with_the_clearance_at_r_opens_with_a_rapid() {
    let tool = drill_tool(6.0);
    let hs = [hole_at(10.0)];
    let t = drill(&params(&tool, &hs, CycleChoice::Peck, 4.0, None, R_PLANE)).expect("a usable chain");
    assert_opens_with_a_rapid_over_the_first_hole(&t);
}

#[test]
fn two_holes_open_with_a_rapid_and_keep_their_traverses() {
    let tool = drill_tool(6.0);
    let hs = [hole_at(10.0), hole_at(30.0)];
    let t = drill(&params(&tool, &hs, CycleChoice::Drill, 0.0, None, 1.0)).expect("a usable chain");
    assert_opens_with_a_rapid_over_the_first_hole(&t);
    assert_eq!(t.cycles.len(), 2);
    // The traverse to the second hole is a real-length rapid between the
    // hole positions; the opening rapid did not eat it.
    assert!(
        t.moves
            .iter()
            .any(|m| m.kind == MoveKind::Rapid && m.from.x == 10.0 && m.to.x == 30.0),
        "the traverse over to the second hole stands in the chain"
    );
}

/// The clearance over R keeps the chain it always was: the generator's own
/// rapid to the R plane has real length, the approach law states nothing
/// ahead of it, and no move is added (#9651's over-R byte identity, on the
/// motion side).
#[test]
fn the_clearance_over_r_keeps_the_generators_own_approach() {
    let tool = drill_tool(6.0);
    let hs = [hole_at(10.0)];
    let t = drill(&params(&tool, &hs, CycleChoice::Deep, 4.0, Some(dp()), 12.0)).expect("a usable chain");
    assert_eq!(t.moves[0].kind, MoveKind::Rapid);
    assert_eq!(
        (t.moves[0].from, t.moves[0].to),
        (Point3::new(10.0, 5.0, 12.0), Point3::new(10.0, 5.0, R_PLANE)),
        "the opening move is the generator's own rapid from the clearance plane"
    );
    assert_eq!(t.moves[0].to.z, R_PLANE, "the rapid lands on the R plane");
}
