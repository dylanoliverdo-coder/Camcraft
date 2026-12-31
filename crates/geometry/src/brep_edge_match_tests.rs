//! Pins of `brep_edge_match` (#6594 S3a): a chain on whole line and circle
//! edges maps to them in walk order, and each hostile or partial case keeps
//! the mesh chain with its named reason.

use super::*;
use crate::brep_faces::{BodyKind, BodySpan, BrepEdge, BrepFaces, EdgeCurve};
use crate::face_ranges::FacetRange;
use std::f64::consts::{FRAC_PI_2, TAU};

fn line(a: [f64; 3], b: [f64; 3], gap: Option<f64>) -> BrepEdge {
    BrepEdge { curve: EdgeCurve::Line { a, b }, faces: vec![0], seam: false, tolerance: 0.01, gap_mm: gap, ends: [a, b] }
}

fn arc(center: [f64; 3], radius: f64, start: f64, sweep: f64) -> BrepEdge {
    let at = |t: f64| [center[0] + radius * t.cos(), center[1] + radius * t.sin(), center[2]];
    BrepEdge {
        curve: EdgeCurve::Circle { center, axis: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0], radius, start, sweep },
        faces: vec![0],
        seam: false,
        tolerance: 0.01,
        gap_mm: Some(0.001),
        ends: [at(start), at(start + sweep)],
    }
}

fn table(edges: Vec<BrepEdge>) -> BrepFaces {
    let n = edges.len();
    BrepFaces {
        ranges: vec![FacetRange { start: 0, end: 0, face: 0 }],
        faces: Vec::new(),
        edges,
        bodies: vec![BodySpan { kind: BodyKind::Solid, facets: 0..0, faces: 0..0, edges: 0..n }],
        chord_mm: 0.01,
    }
}

/// `n` chord points of the arc from `start` over `sweep` (both ends kept
/// unless `closed`), on the circle of radius `r` about `c`.
fn arc_points(c: [f64; 3], r: f64, start: f64, sweep: f64, n: usize, closed: bool) -> Vec<[f64; 3]> {
    let last = if closed { n } else { n + 1 };
    (0..last).map(|i| {
        let t = start + sweep * i as f64 / n as f64;
        [c[0] + r * t.cos(), c[1] + r * t.sin(), c[2]]
    }).collect()
}

/// The square 0..10 by 0..10 at z 0, edges in walk order from the origin.
fn square(gap: Option<f64>) -> Vec<BrepEdge> {
    let p = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]];
    (0..4).map(|i| line(p[i], p[(i + 1) % 4], gap)).collect()
}

fn why(m: ChainEdges) -> &'static str {
    match m {
        ChainEdges::Mesh { why } => why,
        ChainEdges::Exact { edges } => panic!("expected the mesh chain, got exact edges {edges:?}"),
    }
}

#[test]
fn a_closed_square_maps_to_its_four_lines_in_walk_order() {
    let t = table(square(Some(0.002)));
    // Each side split in two, as the mesh can split a rim.
    let pts = [[0.0, 0.0, 0.0], [5.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [5.0, 10.0, 0.0], [0.0, 10.0, 0.0]];
    assert_eq!(chain_edges(&t, &pts, true), ChainEdges::Exact { edges: vec![0, 1, 2, 3] });
    // Started on a side's middle point, the closed walk still maps whole edges.
    let pts = [[5.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0], [0.0, 0.0, 0.0]];
    assert_eq!(chain_edges(&t, &pts, true), ChainEdges::Exact { edges: vec![0, 1, 2, 3] });
}

#[test]
fn a_full_circle_and_an_open_line_then_arc_map_exactly() {
    let c = [3.0, 4.0, -2.0];
    let t = table(vec![arc(c, 5.0, 0.0, TAU)]);
    assert_eq!(chain_edges(&t, &arc_points(c, 5.0, 0.3, TAU, 64, true), true), ChainEdges::Exact { edges: vec![0] });
    // A line into a quarter arc (a rounded corner), open.
    let t = table(vec![line([-10.0, 5.0, 0.0], [0.0, 5.0, 0.0], None), arc([0.0, 0.0, 0.0], 5.0, FRAC_PI_2, -FRAC_PI_2)]);
    let mut pts = vec![[-10.0, 5.0, 0.0]];
    pts.extend(arc_points([0.0, 0.0, 0.0], 5.0, FRAC_PI_2, -FRAC_PI_2, 16, false));
    assert_eq!(chain_edges(&t, &pts, false), ChainEdges::Exact { edges: vec![0, 1] });
}

#[test]
fn a_chain_off_every_edge_by_more_than_the_gap_keeps_the_mesh() {
    let t = table(square(Some(0.002)));
    let pts = [[0.0, 0.05, 0.0], [10.0, 0.05, 0.0]];
    assert_eq!(why(chain_edges(&t, &pts, false)), "a segment of the chain lies on no exact line or circle edge");
}

#[test]
fn the_measured_gap_of_each_edge_sets_its_budget_and_the_stated_tolerance_stands_in() {
    let pts = [[0.0, 0.008, 0.0], [10.0, 0.008, 0.0]];
    // Measured 0.009: the 0.008 offset is inside it.
    assert!(matches!(chain_edges(&table(vec![line([0.0; 3], [10.0, 0.0, 0.0], Some(0.009))]), &pts, false), ChainEdges::Exact { .. }));
    // Measured 0.002: it is not, though the file states 0.01.
    assert_eq!(why(chain_edges(&table(vec![line([0.0; 3], [10.0, 0.0, 0.0], Some(0.002))]), &pts, false)), "a segment of the chain lies on no exact line or circle edge");
    // Not measured: the stated 0.01 applies.
    assert!(matches!(chain_edges(&table(vec![line([0.0; 3], [10.0, 0.0, 0.0], None)]), &pts, false), ChainEdges::Exact { .. }));
}

#[test]
fn a_chain_that_covers_part_of_an_edge_or_leaves_it_midway_keeps_the_mesh() {
    let t = table(square(Some(0.002)));
    assert_eq!(why(chain_edges(&t, &[[2.0, 0.0, 0.0], [10.0, 0.0, 0.0]], false)), "the chain ends inside an exact edge");
    // Off the bottom side at x 5 onto a line that crosses it there.
    let mut edges = square(Some(0.002));
    edges.push(line([5.0, 0.0, 0.0], [5.0, -5.0, 0.0], Some(0.002)));
    edges[0] = line([-5.0, 0.0, 0.0], [10.0, 0.0, 0.0], Some(0.002));
    let t = table(edges);
    let pts = [[-5.0, 0.0, 0.0], [5.0, 0.0, 0.0], [5.0, -5.0, 0.0]];
    assert_eq!(why(chain_edges(&t, &pts, false)), "the chain passes between exact edges away from their ends");
    // A point on the arc's circle but outside its sweep.
    let t = table(vec![arc([0.0; 3], 5.0, 0.0, FRAC_PI_2)]);
    let pts = arc_points([0.0; 3], 5.0, 0.0, std::f64::consts::PI, 32, false);
    assert_eq!(why(chain_edges(&t, &pts, false)), "a segment of the chain lies on no exact line or circle edge");
}

#[test]
fn hostile_tables_and_chains_keep_the_mesh_by_name() {
    let pts = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
    let t = table(square(Some(0.002)));
    assert_eq!(why(chain_edges(&t, &pts[..1], false)), "the chain has fewer than two points");
    assert_eq!(why(chain_edges(&t, &[[0.0, f64::NAN, 0.0], [10.0, 0.0, 0.0]], false)), "a point of the chain is not finite");
    let mut bad = t.clone();
    bad.chord_mm = f64::NAN;
    assert_eq!(why(chain_edges(&bad, &pts, false)), "the face table's chord tolerance is not a length");
    // Two edges on the same line: never a guess between them.
    let mut twin = square(Some(0.002));
    twin.push(line([0.0; 3], [10.0, 0.0, 0.0], Some(0.002)));
    assert_eq!(why(chain_edges(&table(twin), &pts, false)), "a segment of the chain lies on two exact edges");
    // Unread, other, a not-a-length gap, a zero axis, a NaN radius: none is exact.
    let lone = |e: BrepEdge| why(chain_edges(&table(vec![e]), &pts, false));
    let mut e = line([0.0; 3], [10.0, 0.0, 0.0], Some(0.002));
    for curve in [EdgeCurve::Unread, EdgeCurve::Other] {
        e.curve = curve;
        assert_eq!(lone(e.clone()), "a segment of the chain lies on no exact line or circle edge");
    }
    let no = "a segment of the chain lies on no exact line or circle edge";
    assert_eq!(lone(line([0.0; 3], [10.0, 0.0, 0.0], Some(f64::NAN))), no);
    assert_eq!(lone(line([0.0; 3], [10.0, 0.0, 0.0], Some(-0.0005))), no);
    assert_eq!(lone(line([0.0; 3], [10.0, 0.0, 0.0], Some(f64::INFINITY))), no);
    // A line shorter than the vertex weld is no line.
    let short = [[0.0; 3], [0.0005, 0.0, 0.0]];
    assert_eq!(why(chain_edges(&table(vec![line(short[0], short[1], Some(0.0))]), &short, false)), no);
    let c = arc([0.0; 3], 5.0, 0.0, TAU);
    // 64 chords keep each sagitta (0.006 mm) inside the chord tolerance, so
    // the sound circle matches and each bent one fails for its own number.
    let circle = arc_points([0.0; 3], 5.0, 0.0, TAU, 64, true);
    assert_eq!(chain_edges(&table(vec![c.clone()]), &circle, true), ChainEdges::Exact { edges: vec![0] });
    for bent in [
        EdgeCurve::Circle { center: [0.0; 3], axis: [0.0; 3], x: [1.0, 0.0, 0.0], radius: 5.0, start: 0.0, sweep: TAU },
        EdgeCurve::Circle { center: [0.0; 3], axis: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0], radius: f64::NAN, start: 0.0, sweep: TAU },
        EdgeCurve::Circle { center: [0.0; 3], axis: [0.0, 0.0, 1.0], x: [0.0, 0.0, 1.0], radius: 5.0, start: 0.0, sweep: TAU },
        EdgeCurve::Circle { center: [0.0; 3], axis: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0], radius: 5.0, start: 0.0, sweep: 0.0 },
    ] {
        let mut e = c.clone();
        e.curve = bent;
        assert_eq!(why(chain_edges(&table(vec![e]), &circle, true)), no);
    }
    // A sweep of more than one turn, or of none, is no arc.
    let mut e = c.clone();
    e.curve = EdgeCurve::Circle { center: [0.0; 3], axis: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0], radius: 5.0, start: 0.0, sweep: 1.5 * TAU };
    assert_eq!(why(chain_edges(&table(vec![e]), &circle, true)), no);
    let mut e = c.clone();
    e.curve = EdgeCurve::Circle { center: [0.0; 3], axis: [0.0, 0.0, 1.0], x: [1.0, 0.0, 0.0], radius: 5.0, start: 0.0, sweep: 0.0 };
    e.ends = [[5.0, 0.0, 0.0]; 2];
    assert_eq!(why(chain_edges(&table(vec![e]), &[[5.0, 0.0, 0.0], [5.0, 0.001, 0.0]], false)), no);
    // A circle smaller than the vertex weld is no circle.
    let tiny = arc([0.0; 3], 0.0005, 0.0, TAU);
    assert_eq!(why(chain_edges(&table(vec![tiny]), &arc_points([0.0; 3], 0.0005, 0.0, TAU, 8, true), true)), no);
    // The work cap keeps the mesh, never a long match.
    assert_eq!(why(EdgeMatcher::new(&t, 3).chain(&pts, false)), TOO_LARGE);
}

#[test]
fn a_chain_that_comes_back_to_an_edge_keeps_the_mesh() {
    let t = table(square(Some(0.002)));
    let pts = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [10.0, 0.0, 0.0], [5.0, 0.0, 0.0]];
    let got = why(chain_edges(&t, &pts, false));
    assert_eq!(got, "the chain comes back to an exact edge it left");
}

#[test]
fn a_chord_whose_midpoint_leaves_the_circle_by_more_than_the_chord_tolerance_keeps_the_mesh() {
    let t = table(vec![arc([0.0; 3], 5.0, 0.0, TAU)]);
    // Four points: each side cuts 1.46 mm inside the circle.
    let square = arc_points([0.0; 3], 5.0, 0.0, TAU, 4, true);
    assert_eq!(why(chain_edges(&t, &square, true)), "a segment of the chain lies on no exact line or circle edge");
}

#[test]
fn the_chains_of_one_call_share_one_budget_and_the_rest_keep_the_mesh() {
    let t = table(square(Some(0.002)));
    let side = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
    // One segment against four edges costs four tests: the budget pays two.
    let mut m = EdgeMatcher::new(&t, 8);
    assert_eq!(m.chain(&side, false), ChainEdges::Exact { edges: vec![0] });
    assert_eq!(m.chain(&side, false), ChainEdges::Exact { edges: vec![0] });
    for _ in 0..1000 {
        assert_eq!(why(m.chain(&side, false)), BUDGET_SPENT);
    }
    // A chain dearer than the whole budget says so, and costs nothing.
    let mut m = EdgeMatcher::new(&t, 8);
    let long = [[0.0, 0.0, 0.0], [5.0, 0.0, 0.0], [10.0, 0.0, 0.0]];
    assert_eq!(why(m.chain(&[[0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0]], false)), TOO_LARGE);
    assert_eq!(m.chain(&long, false), ChainEdges::Exact { edges: vec![0] });
    assert_eq!(why(m.chain(&side, false)), BUDGET_SPENT);
}
