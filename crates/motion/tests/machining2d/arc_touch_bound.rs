//! #2325: the corner arc touch bound (`arc_touch::TOUCH`, 1e-5 mm) held
//! end to end, on a pocket the public generator emits. A Zigzag pocket
//! posts its rows a gap inside the closing ring (a quarter step, 0.01 mm
//! at most). With corner arcs on, the ring's corner arc starts tangent
//! on the ring's side and bows over the first row: that row is a feed a
//! gap inside the end tangent of the arc. Far past the bound that is a
//! crossing, so the corner stays sharp and the note says so.
//!
//! The gap here is 1.75e-3 mm, the order of the 1e-3 mm the issue names.
//! 1e-3 mm itself is out of reach of this generator: the smallest corner
//! arc is 0.01 mm, the rows stand four gaps apart, and under a gap of a
//! sixth of the radius the second row cuts through the arc's chord at a
//! real angle, which is a crossing at any bound. The exact figures (at
//! the bound, one step past it, 1e-3 mm) are held on a posted path in
//! `blend_cross.rs` and on the predicate in `arc_touch.rs`.
//!
//! Gate map (#2325): covers camcraft_motion::machining2d (arc_touch, blend_cross, arc_cross, pocket_zigzag).
//! Provenance: ours; the tangent of a circle (Euclid, Elements III.16).

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::machining2d::{pocket, PocketParams, PocketStrategy};

const TOOL_R: f64 = 4.0;
/// The side of the cutter-center square: the pocket is this much wider
/// than the tool.
const ROOM: f64 = 0.3;
/// The corner arc radius: the smallest the door lets through.
const RHO: f64 = 0.01;

/// A square pocket `ROOM` wider than the tool: the ring is the square
/// from (4, 4) to (4.3, 4.3).
fn region() -> Region {
    let w = 2.0 * TOOL_R + ROOM;
    let pts = [(0.0, 0.0), (w, 0.0), (w, w), (0.0, w)];
    let outer = Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).unwrap();
    Region::new(vec![outer]).unwrap()
}

fn params(stepover: f64, blend: bool) -> PocketParams {
    PocketParams {
        links: camcraft_motion::links::Links::PLANAR,
        tool_diameter: 2.0 * TOOL_R,
        stepover,
        stock_to_leave: 0.0,
        clearance_z: 5.0,
        retract_z: None,
        top_z: 0.0,
        bottom_z: -2.0,
        stepdown: 2.0,
        feed: 400.0,
        plunge_feed: 80.0,
        climb: true,
        strategy: PocketStrategy::Zigzag,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        optimal_load: camcraft_motion::load::DEFAULT_OPTIMAL_LOAD,
        blend_turns: blend,
        blend_radius: Some(RHO),
    }
}

/// The corners the fillet note counts as refused by the crossing law.
fn crossed_corners(t: &Toolpath) -> usize {
    t.notes
        .iter()
        .filter(|n| n.contains("an arc there would cross another feed"))
        .filter_map(|n| n.strip_prefix("turn blends: ")?.split(' ').next()?.parse::<usize>().ok())
        .sum()
}

/// The ring corners that turn on an arc of the radius: an arc whose
/// center stands `RHO` inside both sides of a corner of the ring.
fn ring_corner_arcs(t: &Toolpath) -> usize {
    let (lo, hi) = (TOOL_R, TOOL_R + ROOM);
    let at = |v: f64, side: f64, inward: f64| (v - (side + inward * RHO)).abs() < 1e-6;
    let seat = |v: f64| at(v, lo, 1.0) || at(v, hi, -1.0);
    t.moves
        .iter()
        .filter_map(|m| m.arc.map(|a| (m, a)))
        .filter(|(m, a)| seat(a.center.x) && seat(a.center.y) && ((m.from.x - a.center.x).hypot(m.from.y - a.center.y) - RHO).abs() < 1e-6)
        .count()
}

/// How far inside the ring's bottom side (y = 4) the lowest row runs.
fn first_row_gap(t: &Toolpath) -> f64 {
    let rows = t.moves.iter().filter(|m| m.kind == MoveKind::Feed && m.from.y == m.to.y && m.from.x != m.to.x);
    let lowest = rows.map(|m| m.from.y).filter(|y| *y > TOOL_R).fold(f64::INFINITY, f64::min);
    lowest - TOOL_R
}

/// A row 1.75e-3 mm inside the end tangent of a corner arc is a crossing
/// in the emitted pocket: each ring corner that would round stays sharp,
/// by name, and the path crosses nowhere.
#[test]
fn a_row_inside_the_end_tangent_of_a_corner_arc_keeps_the_corner_sharp() {
    let region = region();
    let gap = 1.75e-3;
    let t = pocket(&region, &params(4.0 * gap, true)).unwrap();
    assert!(t.is_chained() && t.all_finite());
    // The fixture: the first row runs `gap` inside the ring's side, and
    // the second one stands over the arc (4 gaps on: clear of the chord
    // of a 0.01 mm arc, which ends 0.01 mm up the other side).
    let d = first_row_gap(&t);
    assert!((d - gap).abs() < 1e-9, "the first row runs {d} mm inside the ring, not {gap}");
    assert!(5.0 * gap < RHO && RHO < 6.0 * gap, "only the first row reaches the arc");
    // The seam corner never rounds; the other three would, and each one
    // is refused for the row inside its tangent.
    assert_eq!(crossed_corners(&t), 3, "{:?}", t.notes);
    assert_eq!(ring_corner_arcs(&t), 0, "a corner arc was posted over a row: {:?}", t.notes);
    for tol in [0.01, 0.0005] {
        let crossed = camcraft_motion::verify::crossed_pairs(&t, tol);
        assert!(crossed.is_empty(), "tol={tol}: crossed {crossed:?}");
    }
}

/// The control: the same pocket and radius with the rows 0.01 mm inside
/// the ring (any step of 0.04 mm or more). The first row starts at the
/// arc's center, clear of the arc, so the ring's three corners turn on arcs of
/// the radius. The refusal above is the row's, not the pocket's.
#[test]
fn a_row_clear_of_the_corner_arc_lets_the_corner_round() {
    let region = region();
    let t = pocket(&region, &params(0.1, true)).unwrap();
    assert!(t.is_chained() && t.all_finite());
    let d = first_row_gap(&t);
    assert!((d - RHO).abs() < 1e-9, "the first row runs {d} mm inside the ring");
    assert_eq!(crossed_corners(&t), 0, "{:?}", t.notes);
    assert_eq!(ring_corner_arcs(&t), 3, "{:?}", t.notes);
    assert!(camcraft_motion::verify::crossed_pairs(&t, 0.0005).is_empty());
}
