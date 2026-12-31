//! Pins of [`super::uncovered_tops`] (#9199): our own synthetic blocks.

use super::*;
use crate::geometry::cube;
use crate::stock_sim::{DeclaredGaps, Dexel};

fn slab(x0: f64, x1: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    cube(Point3::new(x0, -10.0, z0), Point3::new(x1, 10.0, z1)).facets.to_vec()
}

/// A channel that lies on its side: open to X10, with a leg over it, a leg under
/// it, and a wall at X-10 to X-5.
fn lying_channel() -> Vec<Triangle> {
    [slab(-10.0, -5.0, 0.0, 30.0), slab(-5.0, 10.0, 20.0, 30.0), slab(-5.0, 10.0, 0.0, 10.0)].concat()
}

/// `declared` is of boxes, each with 12 facets.
fn at(declared: &[Triangle], carried: &[Triangle], x: f64) -> Option<f64> {
    let bodies: Vec<Vec<Triangle>> = declared.chunks(12).map(<[Triangle]>::to_vec).collect();
    uncovered_tops(declared, &bodies, carried, &[x], &[0.3]).map(|t| t[0])
}

#[test]
fn material_between_two_layers_is_read() {
    let full = slab(-10.0, 10.0, 0.0, 30.0);
    let legs = lying_channel();
    assert_eq!(at(&full, &legs, 3.0), Some(20.0), "the hollow, up to the leg over it");
    assert_eq!(at(&full, &legs, -7.0), Some(f64::NEG_INFINITY), "the wall is one layer");
    assert_eq!(at(&legs, &legs, 3.0), Some(f64::NEG_INFINITY), "the same model");
    assert_eq!(at(&slab(-10.0, 10.0, 0.0, 9.0), &legs, 3.0), Some(f64::NEG_INFINITY), "inside the lower leg");
    assert_eq!(at(&slab(-10.0, 10.0, 12.0, 14.0), &legs, 3.0), Some(14.0), "inside the hollow");
    assert_eq!(at(&slab(-10.0, 10.0, -5.0, 9.0), &legs, 3.0), Some(0.0), "under the lower leg");
    assert_eq!(at(&legs, &full, 3.0), None, "a convex stock has one layer");
}

/// A mesh with its facets the other way round has the same layers.
#[test]
fn a_mesh_that_is_inside_out_reads_the_same() {
    let full = slab(-10.0, 10.0, 0.0, 30.0);
    let turned: Vec<Triangle> = lying_channel().iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect();
    assert_eq!(at(&full, &turned, 3.0), Some(20.0));
}

/// The leg over the hollow was cut away: the column stands to the lower leg, and
/// the declared material in the hollow is present up to the cut leg.
#[test]
fn a_hollow_under_a_cut_leg_is_a_gap() {
    let grid = Dexel::block(-10.0, -10.0, 10.0, 10.0, 30.0, 0.5).expect("grid");
    let left = grid.with_tops(&vec![10.0; grid.nx * grid.ny]);
    let full = slab(-10.0, 10.0, 0.0, 30.0);
    let gaps = DeclaredGaps::of(&grid, &full, Some(std::slice::from_ref(&full)), &lying_channel()).expect("readable");
    let filled = gaps.expect("a gap").fill(&left, Ok).expect("filled");
    let top = |x: f64| filled.top_at(filled.col(crate::geo2d::Point2::new(x, 0.25)).expect("on the grid"));
    assert_eq!([top(3.25), top(-7.25)], [20.0, 10.0]);
}

fn stack(spans: &[(f64, f64)]) -> Vec<Triangle> {
    spans.iter().flat_map(|(a, b)| slab(-10.0, 10.0, *a, *b)).collect()
}

/// #9245: each of these models fills Z0 to Z30, however its bodies overlap.
#[test]
fn bodies_that_overlap_leave_no_hollow() {
    for (what, spans) in [
        ("one box", &[(0.0, 30.0)][..]),
        ("three that touch", &[(20.0, 30.0), (10.0, 20.0), (0.0, 10.0)]),
        ("two that overlap", &[(12.0, 30.0), (0.0, 18.0)]),
        ("one in the other", &[(0.0, 30.0), (12.0, 18.0)]),
        ("three in a chain", &[(20.0, 30.0), (5.0, 25.0), (0.0, 10.0)]),
        ("a chain with tops at one height", &[(20.0, 30.0), (5.0, 30.0), (0.0, 10.0)]),
        ("tops and bottoms at one height", &[(0.0, 30.0), (20.0, 30.0), (0.0, 10.0)]),
    ] {
        // X3 is in a facet, and at X0.3 the two facets of each top meet.
        for x in [3.0, 0.3] {
            assert_eq!(at(&stack(spans), &lying_channel(), x), Some(20.0), "{what} at X{x}");
        }
    }
}

/// #9245: a true hollow stays one. The boxes are in another order, so the two
/// meshes are not equal one by one and the bodies are read.
#[test]
fn a_hollow_of_the_declared_model_stays_a_hollow() {
    let legs = lying_channel();
    let turned = [slab(-5.0, 10.0, 0.0, 10.0), slab(-5.0, 10.0, 20.0, 30.0), slab(-10.0, -5.0, 0.0, 30.0)].concat();
    for x in [3.0, -7.0, 0.3] {
        assert_eq!(at(&turned, &legs, x), Some(f64::NEG_INFINITY), "X{x}");
    }
    let apart = stack(&[(20.0, 30.0), (0.0, 10.0)]);
    assert_eq!(at(&apart, &legs, 3.0), Some(f64::NEG_INFINITY), "two legs with no wall");
}

/// #9308: the hollow between closed bodies that share whole faces stays a hollow.
#[test]
fn bodies_that_share_a_face_keep_their_hollow() {
    let wall = [(0.0, 10.0), (10.0, 20.0), (20.0, 30.0)].map(|(a, b)| slab(-10.0, -5.0, a, b)).concat();
    let five = [wall, slab(-5.0, 10.0, 20.0, 30.0), slab(-5.0, 10.0, 0.0, 10.0)].concat();
    for x in [3.0, 0.3, -7.0] {
        assert_eq!(at(&five, &lying_channel(), x), Some(f64::NEG_INFINITY), "X{x}");
    }
}

/// #9245: one closed body whose surfaces do not go in and out in turn: all from
/// the highest to the lowest one is solid.
#[test]
fn a_body_that_crosses_itself_is_solid() {
    // A strip that is wound two times: Z30 to 5 and Z25 to 0, joined at X20.
    let ring = [(-10.0, 30.0), (-10.0, 5.0), (20.0, 5.0), (20.0, 25.0), (-9.0, 25.0), (-9.0, 0.0), (21.0, 0.0), (21.0, 30.0)];
    let mut mesh = Vec::new();
    for (i, (x, z)) in ring.iter().enumerate() {
        let (u, w) = ring[(i + 1) % ring.len()];
        let [a, b, c, d] = [(*x, -10.0, *z), (u, -10.0, w), (u, 10.0, w), (*x, 10.0, *z)].map(|(x, y, z)| Point3::new(x, y, z));
        mesh.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    }
    // The two ends, as fans: their area is not read, only their edges.
    for i in 1..ring.len() - 1 {
        let end = |y: f64, k: usize| Point3::new(ring[k].0, y, ring[k].1);
        mesh.push(Triangle::new(end(-10.0, 0), end(-10.0, i + 1), end(-10.0, i)));
        mesh.push(Triangle::new(end(10.0, 0), end(10.0, i), end(10.0, i + 1)));
    }
    let top = uncovered_tops(&mesh, std::slice::from_ref(&mesh), &lying_channel(), &[3.0], &[0.3]);
    assert_eq!(top, Some(vec![20.0]));
}

/// For a proof of material, a body in another body is a cavity or a second solid, and its winding does not tell which.
#[test]
fn only_what_one_body_alone_has_is_surely_solid() {
    let block = |lo: f64, hi: f64, flip: bool| -> Vec<Triangle> {
        let f = slab(0.0, 10.0, lo, hi);
        if flip { f.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect() } else { f }
    };
    let read = |bodies: &[Vec<Triangle>]| sure_layers(bodies, &[4.0], &[3.0]);
    for (a, b) in [(false, false), (false, true), (true, false), (true, true)] {
        assert_eq!(read(&[block(0.0, 30.0, a), block(10.0, 20.0, b)]), [(0, 30.0, 20.0), (0, 10.0, 0.0)], "one in the other, {a} {b}");
        assert_eq!(read(&[block(0.0, 4.0, a), block(26.0, 30.0, b)]), [(0, 30.0, 26.0), (0, 4.0, 0.0)], "air between them, {a} {b}");
        assert_eq!(read(&[block(0.0, 10.0, a), block(10.0, 30.0, b)]), [(0, 30.0, 0.0)], "one on the other, {a} {b}");
    }
    // Two blocks that overlap in one body do not go in and out in turn.
    let one = [block(0.0, 20.0, false), block(10.0, 30.0, false)].concat();
    assert!(read(&[one]).is_empty());
}
