//! Tests of `open_edge` (#9328). Provenance: our own synthetic meshes.

use super::*;
use crate::geometry::cube;

const TOL: f64 = 1e-3;

fn block(x0: f64, x1: f64, z1: f64) -> Vec<Triangle> {
    cube(Point3::new(x0, 0.0, 0.0), Point3::new(x1, 10.0, z1)).facets.to_vec()
}

fn turned(facets: &[Triangle]) -> Vec<Triangle> {
    facets.iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect()
}

/// The same flat quads, each cut along its other diagonal. Each two facets of
/// `facets` that follow each other are one quad.
fn other_diagonals(facets: &[Triangle]) -> Vec<Triangle> {
    let quad = |two: &[Triangle]| {
        let [f, g] = [two[0], two[1]].map(|t| [t.a, t.b, t.c]);
        let far = *g.iter().find(|p| !f.contains(p)).expect("a quad");
        // The corner of `f` that is not on the diagonal comes first.
        let i = (0..3).find(|i| !g.contains(&f[*i])).expect("a quad");
        let (own, next, last) = (f[i], f[(i + 1) % 3], f[(i + 2) % 3]);
        [Triangle::new(own, next, far), Triangle::new(own, far, last)]
    };
    facets.as_chunks::<2>().0.iter().flat_map(|two| quad(two)).collect()
}

/// `facets` without those that lie wholly at `z`.
fn without(facets: &[Triangle], z: f64) -> Vec<Triangle> {
    facets.iter().filter(|f| [f.a, f.b, f.c].iter().any(|p| p.z != z)).copied().collect()
}

#[test]
fn bodies_that_are_closed_are_closed_together() {
    let one = block(0.0, 10.0, 10.0);
    for (what, facets) in [
        ("a block", one.clone()),
        ("a block with its facets inward", turned(&one)),
        ("a block with one facet turned", [turned(&one[..1]), one[1..].to_vec()].concat()),
        ("a block with one facet two times, one of them turned", [one.clone(), turned(&one[..1])].concat()),
        ("two blocks apart", [one.clone(), block(20.0, 30.0, 10.0)].concat()),
        ("two blocks that share a face", [one.clone(), block(10.0, 20.0, 10.0)].concat()),
        ("two blocks that share a part of a face", [one.clone(), block(10.0, 20.0, 4.0)].concat()),
        ("two blocks that overlap", [one.clone(), block(5.0, 20.0, 10.0)].concat()),
        ("a block two times", [one.clone(), one.clone()].concat()),
        ("a block with one facet two times", [one.clone(), one[..1].to_vec()].concat()),
        ("a block with two sides", [one.clone(), turned(&one)].concat()),
        ("a block with two sides, other diagonals inside", [one.clone(), turned(&other_diagonals(&one))].concat()),
        ("two blocks with the same side", [one.clone(), block(0.0, 20.0, 10.0)].concat()),
        ("two blocks with the same bottom", [one.clone(), block(0.0, 10.0, 4.0)].concat()),
    ] {
        assert_eq!(open_at(&facets, TOL), None, "{what}");
    }
}

/// A block with one more corner M on the diagonal of its top, at `part` of its
/// length and `off` mm to one side. A needle closes the place between them.
fn with_needle(part: f64, off: f64) -> Vec<Triangle> {
    let at = |x: f64, y: f64| Point3::new(x, y, 10.0);
    let (a, b, c, d) = (at(0.0, 0.0), at(10.0, 0.0), at(10.0, 10.0), at(0.0, 10.0));
    let to = off * std::f64::consts::FRAC_1_SQRT_2;
    let m = at(10.0 * part + to, 10.0 * part - to);
    let top = [Triangle::new(a, b, c), Triangle::new(a, c, m), Triangle::new(m, c, d), Triangle::new(a, m, d)];
    [without(&block(0.0, 10.0, 10.0), 10.0), top.to_vec()].concat()
}

/// A needle lies in the plane of its neighbour, so its side is only rounding.
#[test]
fn a_closed_mesh_with_a_needle_is_closed() {
    for part in [0.02, 0.1, 0.5] {
        for off in [-0.0009, -0.0001, -0.000_001, 0.000_001, 0.0001, 0.0009] {
            let one = with_needle(part, off);
            assert_eq!(open_at(&one, TOL), None, "M at {part}, {off} mm");
            // The corners of a binary STL, with the block turned about Z.
            for turn in 0..40 {
                let (sin, cos) = (f64::from(turn) * 0.157).sin_cos();
                let put = |p: Point3| {
                    let [x, y, z] = [p.x * cos - p.y * sin, p.x * sin + p.y * cos, p.z].map(|v| f64::from(v as f32));
                    Point3::new(x, y, z)
                };
                let turned: Vec<Triangle> = one.iter().map(|f| Triangle::new(put(f.a), put(f.b), put(f.c))).collect();
                assert_eq!(open_at(&turned, TOL), None, "M at {part}, {off} mm, turn {turn}");
            }
        }
    }
}

#[test]
fn a_gap_is_found() {
    let one = block(0.0, 10.0, 10.0);
    let no_top = without(&one, 10.0);
    let top: Vec<Triangle> = one.iter().filter(|f| [f.a, f.b, f.c].iter().all(|p| p.z == 10.0)).copied().collect();
    let half = [no_top.clone(), top[..1].to_vec()].concat();
    let far = block(20.0, 30.0, 10.0);
    for (what, facets) in [
        ("no top", no_top.clone()),
        ("no top, with its facets inward", turned(&no_top)),
        ("half a top", half.clone()),
        ("half a top, two times", [half, top[..1].to_vec()].concat()),
        ("no top, two times", [no_top.clone(), no_top.clone()].concat()),
        ("no top, with two sides", [no_top.clone(), turned(&no_top)].concat()),
        ("no top, with two sides, other diagonals inside", [no_top.clone(), turned(&other_diagonals(&no_top))].concat()),
        ("no top, with two sides, beside a closed block",[no_top.clone(), turned(&no_top), far.clone()].concat()),
        ("no top, beside a closed block", [no_top.clone(), far].concat()),
        ("no top and no bottom", without(&no_top, 0.0)),
        ("no facet", Vec::new()),
        ("only a facet with no area", vec![Triangle::new(Point3::ZERO, Point3::ZERO, Point3::ZERO)]),
    ] {
        assert!(open_at(&facets, TOL).is_some(), "{what}");
    }
    let mut bad = one;
    bad.push(Triangle::new(Point3::new(f64::NAN, 0.0, 0.0), Point3::ZERO, Point3::ZERO));
    assert!(open_at(&bad, TOL).is_some(), "a point that is not a number");
}

/// Each edge of this gap has three facets, so only the odd count shows it.
#[test]
fn a_gap_between_closed_blocks_is_found() {
    let at = |x: f64, y: f64| cube(Point3::new(x, y, 0.0), Point3::new(x + 10.0, y + 10.0, 10.0)).facets.to_vec();
    let around = [at(-10.0, 0.0), at(10.0, 0.0), at(0.0, -10.0), at(0.0, 10.0)].concat();
    assert_eq!(open_at(&[around.clone(), at(0.0, 0.0)].concat(), TOL), None);
    assert!(open_at(&[around, without(&at(0.0, 0.0), 10.0)].concat(), TOL).is_some());
}

#[test]
fn a_gap_up_to_the_tolerance_is_closed() {
    let moved = |off: f64| {
        let mut m = block(0.0, 10.0, 10.0);
        if let Some(f) = m.iter_mut().find(|f| [f.a, f.b, f.c].iter().all(|p| p.z == 10.0)) {
            f.a.z += off;
        }
        m
    };
    assert_eq!(open_at(&moved(0.0005), TOL), None);
    assert!(open_at(&moved(0.01), TOL).is_some());
}

/// The place is on an edge of the gap, and it is the same in each run.
#[test]
fn the_place_of_the_gap_is_given() {
    let no_top = without(&block(0.0, 10.0, 10.0), 10.0);
    let at = open_at(&no_top, TOL).expect("open");
    assert_eq!((at.x, at.y, at.z), (0.0, 5.0, 10.0));
}
