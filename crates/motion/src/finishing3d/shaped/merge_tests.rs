//! #1531: the pairwise union against one union of the same
//! outlines, and the cases the merge must not change. The counts and
//! areas are worked out from the parts' numbers.
//!
//! Provenance: our own tests on synthetic parts.

use crate::geo2d::{point_segment_distance, Loop, Point2, Region};
use crate::geometry::{Point3, Triangle};

use super::contact::{Scan, UNION_STEP};
use super::merge::{check_count, stages, union_outlines, MAX_STAGES};
use super::scan_tests::{ramp, RAMP_DEG};
use super::tests::{near, p, pocketed, slab_and_boss, BULL_R1, BULL_R3};
use super::{LoopCount, ShapedTool};

/// How exactly (mm) [`farthest`] finds the largest distance.
pub(super) const SLACK: f64 = 1e-7;

fn edges(region: &Region) -> Vec<[Point2; 2]> {
    let ring = |l: &Loop| {
        let q = l.points();
        (0..q.len()).map(|k| [q[k], q[(k + 1) % q.len()]]).collect::<Vec<_>>()
    };
    region.loops().iter().flat_map(ring).collect()
}

/// The total length of the region's loops.
pub(super) fn length(region: &Region) -> f64 {
    edges(region).iter().map(|[a, b]| (b.x - a.x).hypot(b.y - a.y)).sum()
}

/// The smallest of `max(to a, to b)` over the edges of `to`, and the
/// larger of the two distances to the boundary. Both are infinite when
/// `to` has no edge.
fn piece(a: Point2, b: Point2, to: &[[Point2; 2]]) -> (f64, f64) {
    let (mut both, mut at_a, mut at_b) = (f64::INFINITY, f64::INFINITY, f64::INFINITY);
    for [c, d] in to {
        // Skip an edge when its box is too far from both ends to lower
        // any of the three. A box is never further than its edge.
        let beyond = |q: Point2| {
            let dx = (c.x.min(d.x) - q.x).max(q.x - c.x.max(d.x)).max(0.0);
            let dy = (c.y.min(d.y) - q.y).max(q.y - c.y.max(d.y)).max(0.0);
            dx.max(dy)
        };
        let (near_a, near_b) = (beyond(a), beyond(b));
        if near_a >= both && near_a >= at_a && near_b >= at_b {
            continue;
        }
        let (da, db) = (point_segment_distance(a, *c, *d), point_segment_distance(b, *c, *d));
        both = both.min(da.max(db));
        at_a = at_a.min(da);
        at_b = at_b.min(db);
    }
    (both, at_a.max(at_b))
}

/// An upper bound on the largest distance from a point on `from`'s
/// boundary to `to`'s boundary, at most [`SLACK`] too large apart from
/// float rounding. It is infinite when only `to` is empty.
///
/// The distance to one straight edge is convex, so over a piece of
/// boundary it is largest at an end of the piece. The smallest of these
/// bounds over all edges holds for the whole piece. A piece is halved
/// until its bound is within `SLACK` of a distance one of its ends has.
/// That always happens once the piece is as short as `SLACK`.
///
/// It compares boundaries, not areas. A sharp notch can move further
/// than its sides do, so a large value needs a look but isn't a gouge by
/// itself. It doesn't show which region is closer to the true outline.
pub(super) fn farthest(from: &Region, to: &Region) -> f64 {
    let to = edges(to);
    let mut most = 0.0f64;
    let mut left = edges(from);
    if to.is_empty() && !left.is_empty() {
        return f64::INFINITY;
    }
    while let Some([a, b]) = left.pop() {
        let (bound, reached) = piece(a, b, &to);
        if bound <= most {
            continue;
        }
        if bound - reached <= SLACK {
            most = bound;
            continue;
        }
        let mid = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
        left.push([a, mid]);
        left.push([mid, b]);
    }
    most
}

/// [`farthest`] both ways.
pub(super) fn apart(a: &Region, b: &Region) -> f64 {
    farthest(a, b).max(farthest(b, a))
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    let at = Point2::new;
    Loop::new(vec![at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)]).unwrap()
}

fn count_and_area(region: &Region, outer: usize, holes: usize, area: f64, what: &str) {
    assert_eq!(LoopCount::of(region), LoopCount { outer, holes }, "{what}");
    near(region.area(), area, 1e-9, what);
}

/// The distance itself. A 10 mm square and the same square 0.25 to the
/// right are 0.25 apart. A 10.5 x 10 rectangle has its far side 0.5 from
/// the square's, and a hole's corner at (4, 4) is 4 from the sides.
#[test]
fn the_distance_between_boundaries_is_exact() {
    let one = |l: Loop| Region::union_all(vec![l]).unwrap();
    let square = one(rect(0.0, 0.0, 10.0, 10.0));
    let moved = one(rect(0.25, 0.0, 10.25, 10.0));
    let wide = one(rect(0.0, 0.0, 10.5, 10.0));
    let holed = square.difference(&one(rect(4.0, 4.0, 6.0, 6.0))).unwrap();
    for (other, want) in [(&square, 0.0), (&moved, 0.25), (&wide, 0.5), (&holed, 4.0)] {
        near(apart(&square, other), want, 2.0 * SLACK, "apart");
    }
    assert_eq!(apart(&Region::empty(), &Region::empty()), 0.0);
    assert_eq!(apart(&square, &Region::empty()), f64::INFINITY);
}

/// The corner ball's region, before it grows, from pairs and from one
/// union of the same outlines.
///
/// - **Ramp:** the top covers `c / sin(3.72 deg)` along X on each side
///   of x = 30: 15.41 for R1, so the middle is open past x = 45.41, and
///   46.2 for R3, which is past both ends.
/// - **Slab and boss, T = 4.85:** the boss's walls cover `c` inside, so
///   6 x 6 is open in the middle for R1, and 2 x 2 for R3. The flank
///   covers that later.
/// - **Pocket:** at T = 9.5 (R1) and 8.5 (R3) only the rim is cut. At
///   T = 6 (R1) there are two separate frames, around the outer walls
///   and around the pocket's.
///
/// Each union has `UNION_STEP` for its rounding. The pairs use the
/// stages and 2 more for each outline, and the single union uses 2. Only
/// right-angled crossings make corners here, and moving one side moves
/// such a corner sqrt(2) times as far, so the factor is 1.5. The area
/// can differ by that distance along the whole boundary.
#[test]
fn pairs_give_the_same_region_as_one_union() {
    let ramp_tip = |tool: &ShapedTool| 10.0 + 30.0 * RAMP_DEG.to_radians().tan() - tool.corner;
    let (slope, slab, pocket) = (ramp(0.0).0, slab_and_boss(5.0), pocketed(20.0));
    let mut bad: Vec<String> = Vec::new();
    for (name, mesh, tool, tip, outer, holes) in [
        ("ramp R1", &slope, BULL_R1, ramp_tip(&BULL_R1), 1, 1),
        ("ramp R3", &slope, BULL_R3, ramp_tip(&BULL_R3), 1, 0),
        ("slab and boss R1", &slab, BULL_R1, 4.85, 1, 1),
        ("slab and boss R3", &slab, BULL_R3, 4.85, 1, 1),
        ("pocket rim R1", &pocket, BULL_R1, 9.5, 1, 1),
        ("pocket rim R3", &pocket, BULL_R3, 8.5, 1, 1),
        ("pocket walls R1", &pocket, BULL_R1, 6.0, 2, 2),
    ] {
        let outlines = Scan::new(&tool).outlines(mesh, tip).unwrap();
        let limit = 1.5 * UNION_STEP * f64::from(stages(outlines.len()) + 4);
        let single = Region::union_all(outlines.clone()).unwrap();
        let pairs = union_outlines(outlines).unwrap();
        let counts = (LoopCount::of(&pairs), LoopCount::of(&single));
        let want = LoopCount { outer, holes };
        let distance = apart(&pairs, &single);
        let area = (pairs.area() - single.area()).abs();
        let same = counts == (want, want) && distance <= limit && area <= limit * length(&single);
        if !same {
            bad.push(format!("{name}: {counts:?}, want {want:?}; {distance} apart, limit {limit}; area {area}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A 10 x 10 frame of four 2 mm bars, closed at the second stage. Three
/// stages are needed, so the frame's 6 x 6 hole is there before the last
/// one. The other four outlines are 1 x 1 squares, one in the hole. The
/// area is 100 - 36 + 4 = 68.
///
/// `union_all` fills the hole, so the square in it is gone too: 100 + 3.
#[test]
fn a_hole_from_an_early_stage_is_kept() {
    let outlines = vec![
        rect(0.0, 0.0, 10.0, 2.0),
        rect(8.0, 0.0, 10.0, 10.0),
        rect(0.0, 8.0, 10.0, 10.0),
        rect(0.0, 0.0, 2.0, 10.0),
        rect(4.5, 4.5, 5.5, 5.5),
        rect(20.0, 0.0, 21.0, 1.0),
        rect(22.0, 0.0, 23.0, 1.0),
        rect(24.0, 0.0, 25.0, 1.0),
    ];
    let merged = union_outlines(outlines).unwrap();
    count_and_area(&merged, 5, 1, 68.0, "pairs");
    let filled = Region::union_all(merged.loops().to_vec()).unwrap();
    count_and_area(&filled, 4, 0, 103.0, "the wrong union");
}

/// The outlines here have sides along X and Y, so every crossing is on
/// the lattice and the areas are exact.
#[test]
fn few_odd_duplicate_and_nested_outlines_are_kept() {
    assert!(union_outlines(Vec::new()).unwrap().is_empty());
    let big = rect(0.0, 0.0, 10.0, 10.0);
    assert_eq!(union_outlines(vec![big.clone()]).unwrap(), Region::union_all(vec![big.clone()]).unwrap());
    // Separate squares, so one lost at any stage shows in both numbers.
    for n in [3i32, 5] {
        let squares = (0..n).map(|k| f64::from(k) * 3.0).map(|x| rect(x, 0.0, x + 2.0, 2.0)).collect();
        count_and_area(&union_outlines(squares).unwrap(), n as usize, 0, f64::from(4 * n), "separate squares");
    }
    let same = vec![rect(0.0, 0.0, 4.0, 4.0); 4];
    count_and_area(&union_outlines(same).unwrap(), 1, 0, 16.0, "duplicates");
    let small = rect(3.0, 3.0, 7.0, 7.0);
    for nested in [vec![big.clone(), small.clone()], vec![small.clone(), big.clone()]] {
        count_and_area(&union_outlines(nested).unwrap(), 1, 0, 100.0, "nested");
    }
}

/// A crossed outline is refused in every place, as one union refuses it.
/// Its two triangles don't cancel, so its area doesn't leave it out.
#[test]
fn a_crossed_outline_is_refused_wherever_it_is() {
    let at = Point2::new;
    let crossed = Loop::new(vec![at(0.0, 0.0), at(4.0, 4.0), at(4.0, 0.0), at(0.0, 2.0)]).unwrap();
    assert!(crossed.area().abs() > 1.0);
    for place in 0..5 {
        let mut outlines: Vec<Loop> =
            (0..5i32).map(|k| f64::from(k) * 3.0).map(|x| rect(x, 10.0, x + 2.0, 12.0)).collect();
        outlines[place] = crossed.clone();
        assert!(Region::union_all(outlines.clone()).is_err(), "one union, place {place}");
        assert!(union_outlines(outlines).is_err(), "pairs, place {place}");
    }
}

#[test]
fn two_runs_give_the_same_region() {
    let run = || Scan::new(&BULL_R1).ball(&pocketed(20.0), 6.0).unwrap();
    let first = run();
    assert!(!first.is_empty());
    assert_eq!(first, run());
}

/// `ceil(log2(n))` stages. 2^26 outlines need 26, and one more needs 27.
#[test]
fn too_many_outlines_are_refused() {
    let most = 1usize << MAX_STAGES;
    for (count, want) in
        [(0, 0), (1, 0), (2, 1), (3, 2), (4, 2), (5, 3), (8, 3), (9, 4), (most, 26), (most + 1, 27)]
    {
        assert_eq!(stages(count), want, "{count} outlines");
    }
    assert!(check_count(60_000_000).is_ok() && check_count(most).is_ok());
    assert!(check_count(most + 1).is_err());
}

/// The scan's own rules for facets. The first facet's heights are in the
/// band, so only its NaN in X can refuse it. The second is flat at the
/// tip, so the ball only touches it.
#[test]
fn bad_facets_are_refused_and_touched_ones_are_left_out() {
    let scan = Scan::new(&BULL_R1);
    let facet = |x: f64, z: f64| -> [Triangle; 1] {
        let at = |x: f64, y: f64| -> Point3 { p(x, y, z) };
        [Triangle::new(at(x, 0.0), at(2.0, 0.0), at(0.0, 2.0))]
    };
    assert!(scan.outlines(&facet(f64::NAN, 0.5), 0.0).is_err());
    assert_eq!(scan.outlines(&facet(0.0, 0.5), 0.0).unwrap().len(), 1);
    assert!(scan.outlines(&facet(0.0, 0.0), 0.0).unwrap().is_empty());
}
