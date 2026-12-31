//! Tests of `sheet`, also read through `open_at` (#9414). Provenance: our own
//! synthetic meshes.

use crate::geometry::{Point3, Triangle, cube};
use crate::pick::winding::open_at;

#[path = "sheet_near_tests.rs"]
mod near;

const TOL: f64 = 1e-3;

fn block(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let p = |[x, y, z]: [f64; 3]| Point3::new(x, y, z);
    cube(p(lo), p(hi)).facets.to_vec()
}

fn turned(facets: &[Triangle]) -> Vec<Triangle> {
    facets.iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect()
}

/// The middle block, seen in a mirror at X5: the same walls with other diagonals.
fn mirrored(facets: &[Triangle]) -> Vec<Triangle> {
    let m = |p: Point3| Point3::new(10.0 - p.x, p.y, p.z);
    facets.iter().map(|f| Triangle::new(m(f.a), m(f.b), m(f.c))).collect()
}

/// The block 10 x 10 x 10 at the zero point, without its top.
fn cup() -> Vec<Triangle> {
    let whole = block([0.0; 3], [10.0; 3]);
    whole.into_iter().filter(|f| [f.a, f.b, f.c].iter().any(|p| p.z != 10.0)).collect()
}

/// A closed block against each of the four sides of the cup.
fn around() -> Vec<Triangle> {
    [(-10.0, 0.0), (10.0, 0.0), (0.0, -10.0), (0.0, 10.0)]
        .iter()
        .flat_map(|(x, y)| block([*x, *y, 0.0], [x + 10.0, y + 10.0, 10.0]))
        .collect()
}

/// The mesh turned about two axes and put far off, with the corners of an STL.
fn posed(facets: &[Triangle], turn: f64) -> Vec<Triangle> {
    let (s, c) = turn.sin_cos();
    let (t, k) = (turn * 0.7).sin_cos();
    let put = |p: Point3| {
        let (x, y) = (p.x * c - p.y * s, p.x * s + p.y * c);
        let v = [x + 200.0, y * k - p.z * t - 90.0, y * t + p.z * k + 40.0].map(|v| f64::from(v as f32));
        Point3::new(v[0], v[1], v[2])
    };
    facets.iter().map(|f| Triangle::new(put(f.a), put(f.b), put(f.c))).collect()
}

#[test]
fn a_sheet_between_closed_blocks_is_open() {
    let two_sides = [cup(), turned(&cup())].concat();
    let table = block([-30.0, -30.0, -20.0], [30.0, 30.0, -9.0]);
    for (what, facets) in [
        ("two sides", [around(), two_sides.clone()].concat()),
        ("two sides, other diagonals inside", [around(), cup(), mirrored(&cup())].concat()),
        ("two sides, two times", [around(), two_sides.clone(), two_sides.clone()].concat()),
        ("two sides, 9 mm over a table", [around(), two_sides, table].concat()),
    ] {
        assert!(open_at(&facets, TOL).is_some(), "{what}");
        for i in 1..12 {
            assert!(open_at(&posed(&facets, f64::from(i) * 0.51), TOL).is_some(), "{what}, turn {i}");
        }
    }
}

/// Closed blocks on the rim leave a small hole over the sheet, and its two sides
/// have different facets in the floor. Only the facets in the middle of the
/// floor are free, and none of them is on an edge with more than two facets.
#[test]
fn a_sheet_that_is_free_only_in_its_middle_is_open() {
    // An inner rectangle, and two facets from each side of the floor to it.
    let floor = |lo: [f64; 2], hi: [f64; 2]| -> Vec<Triangle> {
        let ring = |lo: [f64; 2], hi: [f64; 2]| [[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]].map(|[x, y]| Point3::new(x, y, 0.0));
        let (out, mid) = (ring([0.0; 2], [10.0; 2]), ring(lo, hi));
        let side = |k: usize| {
            let n = (k + 1) % 4;
            [Triangle::new(out[k], out[n], mid[n]), Triangle::new(out[k], mid[n], mid[k])]
        };
        let inner = [Triangle::new(mid[0], mid[1], mid[2]), Triangle::new(mid[0], mid[2], mid[3])];
        (0..4).flat_map(side).chain(inner).collect()
    };
    let walls: Vec<Triangle> = cup().into_iter().filter(|f| [f.a, f.b, f.c].iter().any(|p| p.z != 0.0)).collect();
    let lid = [([0.0, 0.0], [4.0, 10.0]), ([6.0, 0.0], [10.0, 10.0]), ([4.0, 0.0], [6.0, 4.0]), ([4.0, 6.0], [6.0, 10.0])]
        .iter()
        .flat_map(|(lo, hi)| block([lo[0], lo[1], 10.0], [hi[0], hi[1], 12.0]))
        .collect::<Vec<_>>();
    let one = floor([3.0, 3.0], [7.0, 7.0]);
    let two = floor([3.7, 4.1], [6.3, 6.6]);
    let facets = [around(), lid, walls.clone(), turned(&walls), one, turned(&two)].concat();
    let at = open_at(&facets, TOL).expect("open");
    assert!(at.x > 4.0 && at.x < 6.0 && at.y > 4.0 && at.y < 6.0 && at.z == 0.0, "{at:?}");
    for i in 1..12 {
        assert!(open_at(&posed(&facets, f64::from(i) * 0.51), TOL).is_some(), "turn {i}");
    }
}

/// The place is on the sheet, under the gap.
#[test]
fn the_place_of_the_sheet_is_given() {
    let at = open_at(&[around(), cup(), turned(&cup())].concat(), TOL).expect("open");
    assert!(at.x > 0.0 && at.x < 10.0 && at.y > 0.0 && at.y < 10.0 && at.z == 0.0, "{at:?}");
}

/// The sheet of 20 mm between closed blocks, or a closed block there, and one
/// more closed body (#9433).
fn over(more: &[Triangle], closed: bool) -> Vec<Triangle> {
    let big = |f: &Triangle| {
        let p = |p: Point3| Point3::new(p.x * 2.0, p.y * 2.0, p.z);
        Triangle::new(p(f.a), p(f.b), p(f.c))
    };
    let middle = if closed { block([0.0; 3], [10.0; 3]) } else { [cup(), turned(&cup())].concat() };
    around().iter().chain(&middle).map(big).chain(more.iter().copied()).collect()
}

fn in_each_pose(what: &str, facets: &[Triangle], is_open: bool) {
    std::thread::scope(|s| {
        s.spawn(|| assert_eq!(open_at(facets, TOL).is_some(), is_open, "{what}"));
        for i in 1..12 {
            s.spawn(move || assert_eq!(open_at(&posed(facets, f64::from(i) * 0.51), TOL).is_some(), is_open, "{what}, turn {i}"));
        }
    });
}

/// #9433: a closed body below the sheet, or over a part of its gap.
#[test]
fn a_sheet_on_or_over_a_closed_body_is_open() {
    let plate = |top: f64, wide: f64| block([-wide, -wide, -10.0], [20.0 + wide, 20.0 + wide, top]);
    let lid = |to: f64| block([0.0, 0.0, 10.0], [20.0, to, 14.0]);
    for (what, more) in [
        ("plate directly below", plate(0.0, 60.0)),
        ("plate of the same size directly below", plate(0.0, 0.0)),
        ("plate 1 mm below", plate(-1.0, 60.0)),
        ("plate 0.05 mm below", plate(-0.05, 60.0)),
        ("plate 0.0039 mm below", plate(-0.0039, 60.0)),
        ("plate 0.002 mm below", plate(-0.002, 60.0)),
        ("plate 0.0011 mm below", plate(-0.0011, 60.0)),
        ("plate 0.0005 mm below", plate(-0.0005, 60.0)),
        ("pad", block([4.0, 4.0, -10.0], [16.0, 16.0, 0.0])),
        ("lid with 6.4 mm open", lid(13.6)),
        ("lid with 3 mm open", lid(17.0)),
        ("plate directly below, lid", [plate(0.0, 60.0), lid(13.6)].concat()),
    ] {
        in_each_pose(what, &over(&more, false), true);
        in_each_pose(&format!("{what}, closed block"), &over(&more, true), false);
    }
}

/// #9477: with more bodies on the line, it has as many facets elsewhere as at the
/// sheet, or more. Only the ways to the side show the sheet.
fn plates_with_more_bodies() -> Vec<(&'static str, Vec<Triangle>)> {
    let wide = |lo: f64, hi: f64| block([-21.0, -22.0, lo], [43.0, 44.0, hi]);
    let same = |lo: f64, hi: f64| block([0.0, 0.0, lo], [20.0, 20.0, hi]);
    let lid = block([0.0, 0.0, 10.0], [20.0, 13.6, 14.0]);
    [
        ("plate and table", vec![wide(-10.0, 0.0), wide(-40.0, -20.0)]),
        ("plate, table and floor", vec![wide(-10.0, 0.0), wide(-40.0, -20.0), wide(-70.0, -50.0)]),
        ("plate, table and lid", vec![wide(-10.0, 0.0), wide(-40.0, -20.0), lid.clone()]),
        ("plate of two layers", vec![wide(-5.0, 0.0), wide(-10.0, -5.0)]),
        ("plate of three layers", vec![wide(-5.0, 0.0), wide(-10.0, -5.0), wide(-15.0, -10.0)]),
        ("plate of two layers, lid", vec![wide(-5.0, 0.0), wide(-10.0, -5.0), lid]),
        ("plate of two layers, the top one 0.003 mm", vec![wide(-0.003, 0.0), wide(-10.0, -0.003)]),
        ("two layers of the same size", vec![same(-5.0, 0.0), same(-10.0, -5.0)]),
        ("plate on a wider plate", vec![same(-5.0, 0.0), wide(-10.0, -5.0)]),
        ("plate in a wider plate", vec![wide(-10.0, 0.0), same(-8.0, -2.0)]),
        ("plate and a body over the gap", vec![wide(-10.0, 0.0), wide(30.0, 40.0)]),
    ]
    .map(|(what, more)| (what, more.concat()))
    .to_vec()
}

/// Each arrangement, straight and in one turned pose, a different one for each.
/// [`a_sheet_on_a_plate_with_more_bodies_is_open_in_each_pose`] has all of them.
#[test]
fn a_sheet_on_a_plate_with_more_bodies_is_open() {
    let check = |i: i32, what: &str, more: &[Triangle]| {
        for (closed, is_open) in [(false, true), (true, false)] {
            let facets = over(more, closed);
            assert_eq!(open_at(&facets, TOL).is_some(), is_open, "{what}, closed block: {closed}");
            assert_eq!(open_at(&posed(&facets, f64::from(i) * 0.51), TOL).is_some(), is_open, "{what}, closed block: {closed}, turn {i}");
        }
    };
    std::thread::scope(|s| {
        for (i, (what, more)) in (1..).zip(plates_with_more_bodies()) {
            s.spawn(move || check(i, what, &more));
        }
    });
}

/// The full matrix: each arrangement in 12 poses, each also with a closed block.
#[test]
#[ignore = "heavy lane (app heavy: lib): 220 s in debug; a_sheet_on_a_plate_with_more_bodies_is_open is the fast pin"]
fn a_sheet_on_a_plate_with_more_bodies_is_open_in_each_pose() {
    for (what, more) in plates_with_more_bodies() {
        in_each_pose(what, &over(&more, false), true);
        in_each_pose(&format!("{what}, closed block"), &over(&more, true), false);
    }
}

/// A block with two walls that are there three times. From the middle, the way
/// through one of them says three bodies and the way back says one. One of the two
/// places is on the diagonal of the bottom, where the facets there say nothing.
#[test]
fn two_ways_with_no_count_in_common_show_a_sheet() {
    let one = block([0.0; 3], [10.0; 3]);
    let wall = |on: fn(&Point3) -> bool| one.iter().filter(|f| [f.a, f.b, f.c].iter().all(on)).copied().collect::<Vec<_>>();
    let (east, bottom) = (wall(|p| p.x == 10.0), wall(|p| p.z == 0.0));
    let tris = [one.clone(), east.clone(), turned(&east), bottom.clone(), turned(&bottom)].concat();
    let mesh = super::Mesh { tris: tris.into(), tol: TOL };
    let up = Point3::new(0.0, 0.0, 1.0);
    for y in [4.0, 6.0] {
        let o = Point3::new(4.0, y, 0.0);
        assert!(mesh.held(o, up, 1.0, 0.0).is_some_and(super::Held::impossible), "Y{y}");
        assert!(matches!(mesh.reads(o, up), super::Reads::NoCount), "Y{y}");
    }
}

/// A patch with two sides on a wall has no thickness, so closed bodies do not
/// give it. A sheet on a closed body is the same mesh.
#[test]
fn a_patch_with_two_sides_on_a_wall_is_open() {
    let one = block([0.0; 3], [10.0; 3]);
    let east = block([10.0, 0.0, 0.0], [20.0, 10.0, 10.0]);
    let wall: Vec<Triangle> = one.iter().filter(|f| [f.a, f.b, f.c].iter().all(|p| p.x == 10.0)).copied().collect();
    in_each_pose("a wall three times", &[one.clone(), wall.clone(), turned(&wall)].concat(), true);
    in_each_pose("a wall four times between two blocks", &[one, east, wall.clone(), turned(&wall)].concat(), true);
}

/// Each facet of a small wall is asked at one place only, and all the facets of
/// a patch there have the same corners. The rounding of a turned mesh puts them
/// all before that place or all behind it.
#[test]
fn a_small_sheet_on_a_closed_body_is_open_in_each_pose() {
    let one = block([0.0; 3], [2.5; 3]);
    let wall: Vec<Triangle> = one.iter().filter(|f| [f.a, f.b, f.c].iter().all(|p| p.x == 2.5)).copied().collect();
    let patch = [one.clone(), wall.clone(), turned(&wall)].concat();
    // The sheet of 2.5 mm between closed blocks, directly on a plate.
    let small = |f: &Triangle| {
        let p = |p: Point3| Point3::new(p.x * 0.125, p.y * 0.125, p.z);
        Triangle::new(p(f.a), p(f.b), p(f.c))
    };
    let on_plate = |closed: bool| {
        let plate = block([-30.0, -30.0, -10.0], [31.0, 33.0, 0.0]);
        over(&[], closed).iter().map(small).chain(plate).collect::<Vec<_>>()
    };
    for (what, facets, is_open) in [
        ("patch", patch, true),
        ("block two times", [one.clone(), one].concat(), false),
        ("sheet on a plate", on_plate(false), true),
        ("closed block on a plate", on_plate(true), false),
    ] {
        let check = |i: i32| assert_eq!(open_at(&posed(&facets, f64::from(i) * 0.031), TOL).is_some(), is_open, "{what}, turn {i}");
        std::thread::scope(|s| {
            for part in 0..8 {
                s.spawn(move || (part * 25..(part + 1) * 25).for_each(check));
            }
        });
    }
}

/// A block with each face in `n` x `n` cells; `flip` takes the other diagonal.
fn grid_block(lo: [f64; 3], hi: [f64; 3], n: usize, flip: bool) -> Vec<Triangle> {
    let at = |i: usize, axis: usize| lo[axis] + (hi[axis] - lo[axis]) * i as f64 / n as f64;
    let mut out = Vec::new();
    for axis in 0..3 {
        let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
        for (end, i, j) in [lo[axis], hi[axis]].into_iter().flat_map(|e| (0..n * n).map(move |k| (e, k / n, k % n))) {
            let p = |i: usize, j: usize| {
                let mut v = [0.0; 3];
                (v[axis], v[u], v[w]) = (end, at(i, u), at(j, w));
                Point3::new(v[0], v[1], v[2])
            };
            let [a, b, c, d] = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            out.extend(if flip { [Triangle::new(a, b, d), Triangle::new(b, c, d)] } else { [Triangle::new(a, b, c), Triangle::new(a, c, d)] });
        }
    }
    out
}

/// A plate with the same cells as the sheet on it, and the same or the other
/// diagonals: the line at the middle of each small facet passes an edge.
#[test]
fn a_fine_sheet_on_a_fine_plate_is_open() {
    for n in [5, 8] {
        for flip in [false, true] {
            let blocks = [(-20.0, 0.0), (20.0, 0.0), (0.0, -20.0), (0.0, 20.0)]
                .iter()
                .flat_map(|(x, y)| grid_block([*x, *y, 0.0], [x + 20.0, y + 20.0, 10.0], n, false));
            let around: Vec<Triangle> = blocks.chain(grid_block([0.0, 0.0, -10.0], [20.0, 20.0, 0.0], n, flip)).collect();
            let middle = grid_block([0.0; 3], [20.0, 20.0, 10.0], n, false);
            let cup: Vec<Triangle> = middle.iter().filter(|f| [f.a, f.b, f.c].iter().any(|p| p.z != 10.0)).copied().collect();
            let what = format!("{n} cells, other diagonals: {flip}");
            in_each_pose(&what, &[around.clone(), cup.clone(), turned(&cup)].concat(), true);
            in_each_pose(&format!("{what}, closed block"), &[around, middle].concat(), false);
        }
    }
}

/// A closed body with the outline `xz`, from Y0 to Y10.
fn bar(xz: &[[f64; 2]]) -> Vec<Triangle> {
    let p = |[x, z]: [f64; 2], y: f64| Point3::new(x, y, z);
    let mut out = Vec::new();
    for (i, a) in xz.iter().enumerate() {
        let b = xz[(i + 1) % xz.len()];
        out.push(Triangle::new(p(*a, 0.0), p(b, 0.0), p(b, 10.0)));
        out.push(Triangle::new(p(*a, 0.0), p(b, 10.0), p(*a, 10.0)));
    }
    for y in [0.0, 10.0] {
        out.extend((1..xz.len() - 1).map(|i| Triangle::new(p(xz[0], y), p(xz[i], y), p(xz[i + 1], y))));
    }
    out
}

/// Bodies that are thin, but thicker than the tolerance at the places that are asked.
#[test]
fn thin_closed_bodies_are_closed() {
    for thick in [0.0011, 0.002, 0.01, 0.1] {
        let plate = block([0.0; 3], [20.0, 20.0, thick]);
        let on = block([0.0, 0.0, thick], [20.0, 20.0, 10.0]);
        assert_eq!(super::free_on_both_sides([plate.clone(), turned(&plate)].concat(), TOL), None, "{thick}, two times");
        assert_eq!(super::free_on_both_sides([plate, on].concat(), TOL), None, "{thick}, under a block");
    }
    for degrees in [0.5_f64, 1.0, 5.0] {
        let wedge = bar(&[[0.0, 0.0], [20.0, 0.0], [20.0, 20.0 * degrees.to_radians().tan()]]);
        in_each_pose(&format!("wedge of {degrees} degrees"), &[wedge.clone(), wedge].concat(), false);
    }
}

/// The exception in the module text: strips of 0.05 mm at the edge of a wedge of
/// 1 degree are less than the tolerance apart. The job is held, not posted.
#[test]
fn a_wedge_with_strips_thinner_than_the_tolerance_reads_as_open() {
    let wedge = |degrees: f64| {
        let up = |x: f64| x * degrees.to_radians().tan();
        bar(&[[0.0, 0.0], [0.05, 0.0], [20.0, 0.0], [20.0, up(20.0)], [0.05, up(0.05)]])
    };
    in_each_pose("5 degrees", &[wedge(5.0), wedge(5.0)].concat(), false);
    assert!(open_at(&[wedge(1.0), wedge(1.0)].concat(), TOL).is_some());
}

/// Some edges have the same uses as at the sheet, but each body is closed.
#[test]
fn closed_blocks_with_the_same_edges_are_closed() {
    let one = block([0.0; 3], [10.0; 3]);
    let east = block([10.0, 0.0, 0.0], [20.0, 10.0, 10.0]);
    for (what, facets) in [
        ("four blocks about a hole", around()),
        ("five blocks", [around(), one.clone()].concat()),
        ("the middle block two times", [around(), one.clone(), turned(&one)].concat()),
        ("the middle block two times, other diagonals", [around(), one.clone(), mirrored(&one)].concat()),
        ("two blocks with one wall", [one.clone(), east].concat()),
        ("a wide block on a block, the two walls there two times", {
            let wide = block([-5.0, -5.0, 10.0], [15.0, 15.0, 20.0]);
            let at_z10 = |f: &&Triangle| [f.a, f.b, f.c].iter().all(|p| p.z == 10.0);
            let again: Vec<Triangle> = one.iter().chain(&wide).filter(at_z10).copied().collect();
            [one, wide, again].concat()
        }),
    ] {
        assert_eq!(open_at(&facets, TOL), None, "{what}");
        for i in 1..12 {
            assert_eq!(open_at(&posed(&facets, f64::from(i) * 0.51), TOL), None, "{what}, turn {i}");
        }
    }
}

/// The tetrahedron at the lowest corner of a block.
fn corner(lo: [f64; 3], hi: [f64; 3]) -> Vec<Triangle> {
    let o = Point3::new(lo[0], lo[1], lo[2]);
    let (x, y, z) = (Point3::new(hi[0], lo[1], lo[2]), Point3::new(lo[0], hi[1], lo[2]), Point3::new(lo[0], lo[1], hi[2]));
    vec![Triangle::new(o, y, x), Triangle::new(o, x, z), Triangle::new(o, z, y), Triangle::new(x, y, z)]
}

/// Closed blocks at places of a coarse grid touch, overlap and share walls and
/// edges in each way. No facet of such a heap is a sheet. (If an edge has an
/// odd count is a different question, `open_edge`.)
#[test]
fn no_heap_of_closed_blocks_has_a_sheet() {
    std::thread::scope(|s| {
        for part in 0..8 {
            s.spawn(move || (0..50).for_each(|k| check_heap(part * 50 + k)));
        }
    });
}

fn check_heap(heap: u32) {
    let mut seed = 9414 + u64::from(heap) * 7919;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    let mut facets = Vec::new();
    for _ in 0..2 + next(5) {
        let lo = [0; 3].map(|_| next(4) as f64 * 5.0);
        let hi = lo.map(|v| v + 5.0 * (1 + next(3)) as f64);
        // In each second heap, some bodies are a tetrahedron in the block.
        let one = if heap % 2 == 1 && next(2) == 0 { corner(lo, hi) } else { block(lo, hi) };
        match next(4) {
            0 => facets.extend([one.clone(), turned(&one)].concat()),
            1 => facets.extend(turned(&one)),
            _ => facets.extend(one),
        }
    }
    let far = posed(&facets, f64::from(heap) * 0.37);
    assert_eq!(super::free_on_both_sides(facets, TOL), None, "heap {heap}");
    assert_eq!(super::free_on_both_sides(far, TOL), None, "heap {heap}, turned");
}
