//! #1531: the bull corner's scan error and pad, measured as
//! distances. The expected values come from the parts' numbers and the
//! cutter's profile, never from a planner routine.
//!
//! Provenance: our own tests on synthetic parts.

use crate::geo2d::Point2;
use crate::geometry::{Point3, Triangle};

use super::contact::{Scan, CONTACT_PAD};
use super::tests::{at, p, pocketed, BULL_R1, BULL_R3};
use super::LoopCount;

/// The ramp's slope.
pub(super) const RAMP_DEG: f64 = 3.72;

/// The closed ramp, turned by `turn` about Z: 60 x 20, with its base at
/// z 0 and upright sides. Its top rises along X from z 10 at x = 0.
/// Returns the mesh and its two long top edges.
pub(super) fn ramp(turn: f64) -> (Vec<Triangle>, [[Point3; 2]; 2]) {
    let (sin, cos) = turn.sin_cos();
    let high = 10.0 + 60.0 * RAMP_DEG.to_radians().tan();
    let at = |x: f64, y: f64, z: f64| p(x * cos - y * sin, x * sin + y * cos, z);
    let corners = [(0.0, 0.0, 10.0), (60.0, 0.0, high), (60.0, 20.0, high), (0.0, 20.0, 10.0)];
    let low = corners.map(|(x, y, _)| at(x, y, 0.0));
    let top = corners.map(|(x, y, z)| at(x, y, z));
    let mut quads = vec![[low[0], low[3], low[2], low[1]], top];
    quads.extend((0..4).map(|k| [low[k], low[(k + 1) % 4], top[(k + 1) % 4], top[k]]));
    let mesh = quads
        .iter()
        .flat_map(|q| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])])
        .collect();
    (mesh, [[top[0], top[1]], [top[3], top[2]]])
}

/// Adds a line to `bad` if `got` isn't within `tol` of `want`. A NaN
/// counts as bad.
fn check(bad: &mut Vec<String>, got: f64, want: f64, tol: f64, what: &str) {
    let ok = (got - want).abs() <= tol;
    if !ok {
        bad.push(format!("{what}: got {got}, want {want} within {tol}"));
    }
}

/// The distance from a segment to a flat horizontal disc of radius
/// `core`, centred at `centre` and height `z`. It is convex along the
/// segment, so a ternary search finds it.
fn to_core(edge: &[Point3; 2], centre: Point2, z: f64, core: f64) -> f64 {
    let [a, b] = edge;
    let at = |t: f64| {
        let (x, y) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        let out = ((x - centre.x).hypot(y - centre.y) - core).max(0.0);
        out.hypot(z - (a.z + (b.z - a.z) * t))
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..100 {
        let third = (hi - lo) / 3.0;
        if at(lo + third) < at(hi - third) {
            hi -= third;
        } else {
            lo += third;
        }
    }
    at((lo + hi) * 0.5)
}

/// A closed ramp's long top edge, at a level where the edge passes
/// `T + c` at its middle (x = 30). There the ball's outline is an
/// ellipse whose radius of curvature reaches `c / sin^2(3.72 deg)`, and
/// the flank doesn't cover that part of the edge.
///
/// The cutter holds every point within `c` of its core disc (radius
/// `R - c`, at `T + c`). So neither top edge may come closer than `c` to
/// that disc, anywhere along the contour. Corners alone would miss a
/// chord's middle, so the points are at most 0.02 mm apart. The nearest
/// must also be within the pad: along a straight wall, the edge's point
/// at `T + c` is `c` plus the pad away.
///
/// The directions are `ceil(pi sqrt(2 c / 0.0001))`: 445 for c = 1 and
/// 770 for c = 3. Each wall normal is tested on a direction and halfway
/// between two. With the 0.006 chords of the ball paths, no points are
/// added here. Then each chord is up to
/// `(c / sin^2) (1 - cos(pi / n)) = 0.0059` deep, and the pad covers
/// only 0.0005 of it. The edge would be about 0.005 inside the cutter in
/// all four cases.
#[test]
fn a_long_sloping_edge_stays_outside_the_corner() {
    // Every bad case is listed, so the first one can't hide the others.
    let mut bad: Vec<String> = Vec::new();
    for (tool, directions) in [(BULL_R1, 445), (BULL_R3, 770)] {
        assert_eq!(Scan::new(&tool).directions(), directions);
        let step = std::f64::consts::TAU / directions as f64;
        // The y = 0 wall faces 270 degrees before the turn.
        let wall = 1.5 * std::f64::consts::PI;
        let on = (wall / step).ceil() * step - wall;
        for turn in [on, on + 0.5 * step] {
            let (mesh, edges) = ramp(turn);
            let z = 10.0 + 30.0 * RAMP_DEG.to_radians().tan();
            let core = tool.radius() - tool.corner;
            let level = at(&mesh, &tool, z - tool.corner);
            let what = format!("corner {}, turn {turn}", tool.corner);
            if level.kept() != (LoopCount { outer: 1, holes: 0 }) {
                bad.push(format!("{what}: {:?}", level.kept()));
                continue;
            }
            check(&mut bad, level.tip, z - tool.corner, 1e-6, &format!("{what}, tip"));
            let disc_z = level.tip + tool.corner;
            let ring = &level.contours[0].points;
            let mut nearest = f64::INFINITY;
            for (k, &a) in ring.iter().enumerate() {
                let b = ring[(k + 1) % ring.len()];
                let n = ((b.x - a.x).hypot(b.y - a.y) / 0.02).ceil().max(1.0) as usize;
                for i in 0..n {
                    let t = i as f64 / n as f64;
                    let c = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                    for edge in &edges {
                        nearest = nearest.min(to_core(edge, c, disc_z, core));
                    }
                }
            }
            let gap = nearest - tool.corner;
            if !(0.0..=CONTACT_PAD + 2e-6).contains(&gap) {
                bad.push(format!("{what}: gap {gap}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A bull's pocket hole. Its sides are straight, so each one is exactly
/// the cutter's radius at the rim, plus the pad, from its wall. The
/// pocket is 20 wide (x and y from 10 to 30) with its rim at z 10.
/// - T = 9.5 with R1: the rim is at h = 0.5, below the corner's top, so
///   only the corner region makes the hole: 3 + sqrt(0.75) = 3.866025.
/// - T = 8.5 with R3: the rim is at h = 1.5: 1 + sqrt(6.75) = 3.598076.
/// - T = 6 with R1: the flank makes it: 4.
///
/// The 2e-5 allowance is 25 times smaller than the pad, so a missing pad
/// on either region fails.
#[test]
fn a_bull_pocket_hole_has_the_pad_on_every_side() {
    let part = pocketed(20.0);
    let mut bad: Vec<String> = Vec::new();
    for (tool, tip, radius) in [
        (BULL_R1, 9.5, 3.0 + 0.75f64.sqrt()),
        (BULL_R3, 8.5, 1.0 + 6.75f64.sqrt()),
        (BULL_R1, 6.0, 4.0),
    ] {
        let level = at(&part, &tool, tip);
        let what = format!("corner {}, T = {tip}", tool.corner);
        if !level.agrees() {
            bad.push(format!("{what}: {:?} {:?} {:?}", level.bare, level.padded, level.kept()));
        }
        let [_, hole] = level.contours.as_slice() else {
            bad.push(format!("{what}: {:?}", level.kept()));
            continue;
        };
        if level.kept() != (LoopCount { outer: 1, holes: 1 }) || !hole.hole {
            bad.push(format!("{what}: {:?}", level.kept()));
            continue;
        }
        let span = |pick: fn(&Point2) -> f64| {
            let start = (f64::INFINITY, f64::NEG_INFINITY);
            hole.points.iter().map(pick).fold(start, |(lo, hi), v| (lo.min(v), hi.max(v)))
        };
        for (axis, (lo, hi)) in [("x", span(|q| q.x)), ("y", span(|q| q.y))] {
            check(&mut bad, lo - 10.0, radius + CONTACT_PAD, 2e-5, &format!("{what}, low {axis}"));
            check(&mut bad, 30.0 - hi, radius + CONTACT_PAD, 2e-5, &format!("{what}, high {axis}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A vertex whose tangents turn by less than one direction step. The
/// edges to (0, 0.1) meet it at atan(0.1 / 15), so the tangent turns by
/// 0.013333 there. A step is 0.014120. The turn puts +Y halfway between
/// two directions (111 and 112 of 445), so neither of them picks the
/// vertex. The facet is at the ball's centre height, so the outline
/// reaches 0.1 + 1 = 1.1 along the turned +Y. A scan of the whole facet
/// reaches only cos(pi / 445) = 0.999975.
#[test]
fn a_vertex_between_two_directions_is_kept() {
    let turn = (111.5 / 445.0 * 360.0 - 90.0f64).to_radians();
    let (sin, cos) = turn.sin_cos();
    // The scan's plane is 1e-6 over T + c, and that moves the outline by
    // far less than the allowance.
    let at = |x: f64, y: f64| p(x * cos - y * sin, x * sin + y * cos, 1.0);
    let facet = [Triangle::new(at(-15.0, 0.0), at(15.0, 0.0), at(0.0, 0.1))];
    let region = Scan::new(&BULL_R1).ball(&facet, 0.0).unwrap();
    let reaches = |y: f64| region.contains(Point2::new(-y * sin, y * cos));
    assert!(reaches(1.1 - 1.1e-4), "the vertex is lost");
    assert!(!reaches(1.1 + 1e-5), "the scan reaches too far");
}
