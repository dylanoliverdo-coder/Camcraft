//! Two closed solids that share volume (#9034): bars that cross with no
//! facet centre of the one inside the other are found at each angle and
//! for each number of facets; bodies that touch, or that share float
//! dust, stay clear.
//!
//! Gate map (#9034): covers sim::fixture_mesh::overlap,
//! sim::fixture_mesh::sheet.
//! Provenance: our own geometry; the law is the Prime Directive's.

use camcraft_sim::fixture_mesh::FixtureMesh;
use camcraft_sim::geometry::{Point3, Triangle};

const DEPTH: f64 = 0.05;

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

/// A closed, outward box: 12 facets sharing 8 exact corners.
fn cube(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    box_split(lo, hi, false)
}

/// The same box, each face split on the other diagonal.
fn other_diagonal(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    box_split(lo, hi, true)
}

fn box_split(lo: [f64; 3], hi: [f64; 3], other: bool) -> Vec<Triangle> {
    let c = |i: usize| {
        p(
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        )
    };
    [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]
        .iter()
        .flat_map(|q| {
            if other {
                [Triangle::new(c(q[0]), c(q[1]), c(q[3])), Triangle::new(c(q[1]), c(q[2]), c(q[3]))]
            } else {
                [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))]
            }
        })
        .collect()
}

/// Each facet cut into four at its edge midpoints, `n` times over.
fn finer(tris: Vec<Triangle>, n: usize) -> Vec<Triangle> {
    let mid = |a: Point3, b: Point3| p((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, (a.z + b.z) / 2.0);
    (0..n).fold(tris, |all, _| {
        all.iter()
            .flat_map(|t| {
                let (ab, bc, ca) = (mid(t.a, t.b), mid(t.b, t.c), mid(t.c, t.a));
                [
                    Triangle::new(t.a, ab, ca),
                    Triangle::new(ab, t.b, bc),
                    Triangle::new(ca, bc, t.c),
                    Triangle::new(ab, bc, ca),
                ]
            })
            .collect()
    })
}

/// `tris` turned by `deg` about X, then about Z.
fn turned(tris: &[Triangle], about_x: f64, about_z: f64) -> Vec<Triangle> {
    let (sx, cx) = about_x.to_radians().sin_cos();
    let (sz, cz) = about_z.to_radians().sin_cos();
    let f = |q: Point3| {
        let (y, z) = (q.y * cx - q.z * sx, q.y * sx + q.z * cx);
        p(q.x * cz - y * sz, q.x * sz + y * cz, z)
    };
    tris.iter().map(|t| Triangle::new(f(t.a), f(t.b), f(t.c))).collect()
}

fn moved(tris: &[Triangle], d: [f64; 3]) -> Vec<Triangle> {
    let f = |q: Point3| p(q.x + d[0], q.y + d[1], q.z + d[2]);
    tris.iter().map(|t| Triangle::new(f(t.a), f(t.b), f(t.c))).collect()
}

/// The witness of the overlap. The two orders must agree that there is one.
fn meet(a: &[Triangle], b: &[Triangle]) -> Option<Point3> {
    let (a, b) = (FixtureMesh::build(a).unwrap(), FixtureMesh::build(b).unwrap());
    let hit = a.overlap(&b, DEPTH);
    assert_eq!(hit.is_some(), b.overlap(&a, DEPTH).is_some(), "the order of the bodies decides nothing");
    if let Some(w) = hit {
        assert!(a.contains(w) && b.contains(w), "the witness {w:?} is in the two bodies");
    }
    hit
}

/// The bar of each row of the issue lies along X; the test turns it.
fn pairs() -> [(Vec<Triangle>, Vec<Triangle>); 4] {
    [
        (cube([-50.0, -10.0, 0.0], [50.0, 10.0, 10.0]), cube([-52.0, -12.0, 0.0], [52.0, 12.0, 12.0])),
        (cube([-50.0, -10.0, 5.0], [50.0, 10.0, 15.0]), cube([-52.0, -12.0, 0.0], [52.0, 12.0, 20.0])),
        (cube([-40.0, -10.0, 0.0], [40.0, 10.0, 10.0]), cube([-42.0, -12.0, -1.0], [42.0, 12.0, 11.0])),
        (cube([-100.0, -5.0, 5.0], [100.0, 5.0, 15.0]), cube([-30.0, -30.0, 0.0], [30.0, 30.0, 20.0])),
    ]
}

#[test]
fn bars_that_cross_are_found_at_each_angle() {
    for (row, (bar, block)) in pairs().iter().enumerate() {
        for step in 0..=36 {
            let deg = f64::from(step) * 5.0;
            // A bar that lies inside its own block has no crossing: that
            // is the other question, and a point of the bar answers it.
            let bar = turned(bar, 0.0, deg);
            let block_mesh = FixtureMesh::build(block).unwrap();
            let inside = bar.iter().all(|t| [t.a, t.b, t.c].into_iter().all(|q| block_mesh.contains(q)));
            assert!(meet(&bar, block).is_some() || inside, "row {row} at {deg} degrees");
        }
        assert!(meet(&turned(bar, 0.0, 90.0), block).is_some(), "row {row}, the turn of the issue");
        assert!(meet(&turned(bar, 13.0, 77.0), block).is_some(), "row {row}, tilted");
    }
}

#[test]
fn the_number_of_facets_decides_nothing() {
    for (row, (bar, block)) in pairs().iter().enumerate() {
        for (i, j) in [(0, 2), (2, 0), (3, 3)] {
            let (bar, block) = (finer(turned(bar, 0.0, 90.0), i), finer(block.clone(), j));
            assert!(meet(&bar, &block).is_some(), "row {row}, cut {i} and {j} times");
        }
    }
}

#[test]
fn an_edge_grid_on_the_other_body_hides_no_overlap() {
    // Every crossing runs along facet edges of both bodies.
    let a = finer(cube([0.0, 0.0, 0.0], [8.0, 8.0, 8.0]), 2);
    let b = finer(cube([4.0, 4.0, 4.0], [12.0, 12.0, 12.0]), 2);
    assert!(meet(&a, &b).is_some());
}

#[test]
fn an_inside_out_bar_is_found() {
    let (bar, block) = &pairs()[1];
    let flipped: Vec<_> = turned(bar, 0.0, 90.0).iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect();
    assert!(meet(&flipped, block).is_some());
}

#[test]
fn bodies_that_touch_are_clear() {
    let block = cube([-50.0, -10.0, 0.0], [50.0, 10.0, 10.0]);
    // A strap across the top, a jaw at the side, a bar under the block,
    // an edge on an edge and a corner on a corner.
    for (name, other) in [
        ("strap", cube([-10.0, -50.0, 10.0], [10.0, 50.0, 20.0])),
        ("jaw", cube([-20.0, 10.0, -5.0], [20.0, 30.0, 8.0])),
        ("bar", cube([-10.0, -50.0, -10.0], [10.0, 50.0, 0.0])),
        ("edge", cube([-20.0, 10.0, 10.0], [20.0, 30.0, 20.0])),
        ("corner", cube([50.0, 10.0, 10.0], [60.0, 20.0, 20.0])),
        ("far", cube([60.0, 20.0, 20.0], [70.0, 30.0, 30.0])),
    ] {
        for cut in [0, 2] {
            assert_eq!(meet(&block, &finer(other.clone(), cut)), None, "{name}, cut {cut} times");
        }
    }
}

#[test]
fn mated_faces_in_float_dust_are_clear_at_each_angle() {
    let block = cube([-50.0, -10.0, 0.0], [50.0, 10.0, 10.0]);
    let strap = cube([-10.0, -50.0, 10.0], [10.0, 50.0, 20.0]);
    for (x, z) in [(0.0, 0.0), (0.0, 33.0), (17.0, 45.0), (71.0, 123.0)] {
        for dust in [-1e-3, -1e-6, -1e-9, 0.0] {
            let (a, b) = (turned(&block, x, z), turned(&moved(&strap, [0.0, 0.0, dust]), x, z));
            assert_eq!(meet(&a, &b), None, "turned {x} and {z}, {dust} mm deep");
        }
    }
}

#[test]
fn an_overlap_counts_from_the_depth_on() {
    let block = cube([-50.0, -10.0, 0.0], [50.0, 10.0, 10.0]);
    let strap = |deep: f64| cube([-10.0, -50.0, 10.0 - deep], [10.0, 50.0, 20.0]);
    assert_eq!(meet(&block, &strap(0.04)), None);
    assert!(meet(&block, &strap(0.06)).is_some());
}

fn flipped(tris: &[Triangle]) -> Vec<Triangle> {
    tris.iter().map(|t| Triangle::new(t.a, t.c, t.b)).collect()
}

#[test]
fn a_body_that_winds_the_other_way_than_its_neighbour_is_found() {
    let block = cube([-52.0, -12.0, 0.0], [52.0, 12.0, 12.0]);
    let plate = cube([-60.0, -60.0, -40.0], [60.0, 60.0, -10.0]);
    for (z0, hit) in [(5.0, true), (11.0, true), (12.0, false)] {
        let strap = cube([-7.0, -50.0, z0], [9.0, 50.0, z0 + 10.0]);
        for deg in [0.0, 17.0, 45.0] {
            for steel in [[plate.clone(), flipped(&strap)].concat(), [flipped(&plate), strap.clone()].concat()] {
                assert_eq!(meet(&turned(&steel, 0.0, deg), &block).is_some(), hit, "from Z {z0}, turned {deg}");
            }
        }
    }
}

#[test]
fn only_a_surface_with_nothing_behind_it_is_a_sheet() {
    let has = |t: &[Triangle]| FixtureMesh::build(t).unwrap().has_sheet();
    let a = cube([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]);
    let twice = [a.clone(), flipped(&a)].concat();
    assert!(has(&twice) && has(&turned(&twice, 13.0, 77.0)));
    // A doubled body beside a sound one, and a fin on a sound one.
    assert!(has(&[twice, moved(&a, [40.0, 0.0, 0.0])].concat()));
    let fin = [Triangle::new(p(10.0, 0.0, 0.0), p(20.0, 0.0, 0.0), p(10.0, 0.0, 10.0))];
    assert!(has(&[a.clone(), fin.to_vec(), flipped(&fin)].concat()));
    // A wall between two bodies has steel on its two sides: the mirror of a
    // box on its face X 0 has the facets of that face in the other winding.
    let mirror = |q: Point3| p(-q.x, q.y, q.z);
    let beside: Vec<_> = a.iter().map(|t| Triangle::new(mirror(t.a), mirror(t.c), mirror(t.b))).collect();
    assert!(!has(&a) && !has(&flipped(&a)) && !has(&[a, beside].concat()));
}

/// #9146: a second copy of the long strap whose facets are not the same
/// triangles. The pair test misses it; both sides of each facet are empty.
#[test]
fn a_second_copy_with_other_facets_is_a_sheet() {
    let has = |t: &[Triangle]| FixtureMesh::build(t).expect("closed").has_sheet();
    let lo = [-7.0, -50.0, 5.0];
    let hi = [9.0, 50.0, 15.0];
    let strap = cube(lo, hi);
    let other = flipped(&other_diagonal(lo, hi));
    assert!(has(&[strap.clone(), other].concat()), "the other diagonal");
    let d = 0.001;
    let (lo2, hi2) = (
        [lo[0] + d, lo[1] + d, lo[2] + d],
        [hi[0] - d, hi[1] - d, hi[2] - d],
    );
    let smaller = flipped(&cube(lo2, hi2));
    assert!(has(&[strap, smaller].concat()), "0.001 mm smaller on each side");
    // The sample stands 0.002 mm off the facet. A closed solid of 0.02 mm
    // still has steel on one side, and so does one of 0.05 mm (#9068).
    assert!(!has(&cube([0.0, 0.0, 0.0], [20.0, 20.0, 0.02])), "a solid 0.02 mm thick");
    assert!(!has(&cube([0.0, 0.0, 0.0], [20.0, 20.0, 0.05])), "a solid 0.05 mm thick");
}

/// #9146: one facet does not decide for its shell. The steel over the strip
/// beside the sharp edge of this wedge is 0.0008 mm, less than the sample
/// reaches; and a sheet that stands on a plate has steel under its foot.
#[test]
fn a_shell_is_a_sheet_by_most_of_its_area() {
    let has = |t: &[Triangle]| FixtureMesh::build(t).expect("closed").has_sheet();
    let ring = [(0.0, 0.0), (0.003, 0.0), (20.0, 0.0), (20.0, 10.0)];
    let at = |i: usize, y: f64| p(ring[i % 4].0, y, ring[i % 4].1);
    let mut wedge = Vec::new();
    for i in 0..4 {
        let (a, b, c, d) = (at(i, 0.0), at(i + 1, 0.0), at(i + 1, 30.0), at(i, 30.0));
        wedge.extend([Triangle::new(a, c, b), Triangle::new(a, d, c)]);
    }
    for i in 0..2 {
        wedge.push(Triangle::new(at(3, 0.0), at(i, 0.0), at(i + 1, 0.0)));
        wedge.push(Triangle::new(at(3, 30.0), at(i + 1, 30.0), at(i, 30.0)));
    }
    assert!(!has(&wedge) && !has(&flipped(&wedge)), "a sound wedge");
    let (lo, hi) = ([-7.0, -50.0, 5.0], [9.0, 50.0, 15.0]);
    let sheet = [cube(lo, hi), flipped(&other_diagonal(lo, hi))].concat();
    let plate = cube([-60.0, -60.0, -10.0], [60.0, 60.0, 5.0]);
    assert!(!has(&plate), "a sound plate");
    assert!(has(&[plate, sheet].concat()), "a sheet that stands on a plate");
}

/// #9147: the wall of a closed cavity winds the other way than the outside
/// of its body, and it is no second copy of it. There is steel on one side
/// of each facet, and the cavity itself is empty.
#[test]
fn a_body_with_a_cavity_is_judged_by_its_steel() {
    let outside = cube([0.0, 0.0, 0.0], [40.0, 40.0, 40.0]);
    let cavity = |lo: f64, hi: f64| flipped(&cube([lo; 3], [hi; 3]));
    // The last wall is 0.05 mm: thin, and still steel.
    for (lo, hi) in [(10.0, 30.0), (1.0, 39.0), (0.05, 39.95)] {
        let hollow = [outside.clone(), cavity(lo, hi)].concat();
        for (x, z) in [(0.0, 0.0), (13.0, 77.0)] {
            for steel in [turned(&hollow, x, z), flipped(&turned(&hollow, x, z))] {
                assert!(!FixtureMesh::build(&steel).expect("closed").has_sheet(), "cavity {lo} to {hi}, turned {x} and {z}");
            }
        }
    }
    let hollow = [outside, cavity(10.0, 30.0)].concat();
    for (name, other, hit) in [
        ("through the outside", cube([-5.0, 15.0, 15.0], [5.0, 25.0, 25.0]), true),
        ("through the wall of the cavity", cube([5.0, 15.0, 15.0], [15.0, 25.0, 25.0]), true),
        ("through the whole body", cube([-5.0, 15.0, 15.0], [45.0, 25.0, 25.0]), true),
        ("free in the cavity", cube([12.0, 12.0, 12.0], [28.0, 28.0, 28.0]), false),
        ("on the floor of the cavity", cube([12.0, 12.0, 10.0], [28.0, 28.0, 28.0]), false),
    ] {
        for (x, z) in [(0.0, 0.0), (13.0, 77.0)] {
            for steel in [hollow.clone(), flipped(&hollow)] {
                let found = meet(&turned(&steel, x, z), &turned(&other, x, z));
                assert_eq!(found.is_some(), hit, "{name}, turned {x} and {z}");
            }
        }
    }
}

#[test]
fn a_depth_that_is_no_length_finds_nothing() {
    let (bar, block) = &pairs()[1];
    let (a, b) = (FixtureMesh::build(&turned(bar, 0.0, 90.0)).unwrap(), FixtureMesh::build(block).unwrap());
    for depth in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(a.overlap(&b, depth), None, "{depth}");
    }
}
