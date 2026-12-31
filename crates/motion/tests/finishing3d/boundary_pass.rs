//! #5591: the boundary pass of the Parallel 3D Finish is held to the edge
//! of the region that the raster lines cut. The pass follows the rectangle
//! around the lines. On a square block cut along a side (0 and 90 degrees)
//! that rectangle is the edge, and the pass runs all four sides at its own
//! feed. On a turned direction (30, 45 degrees), a round face and an L
//! shaped face the rectangle leaves most of the edge uncut, so the
//! operation is refused by name. A model without shallow ground has no
//! raster for the pass and is refused too. The link from the end of the
//! pass to the first line is a feed move only where the ball's sweep is
//! clear: a spike between the two makes it retract, and the note says so.
//!
//! Gate map (#5591): covers camcraft_motion::finishing3d (boundary_pass,
//! raster, gaplink).
//! Provenance: our own regression of the review of #6683; analytic block,
//! disk and spike fixtures; no vendor material consulted.

use camcraft_motion::cl::{Move, MoveKind, Toolpath};
use camcraft_motion::geo2d::Point2;
use camcraft_motion::finishing3d::{
    parallel_with_angle, parallel_with_boundary, parallel_with_boundary_plan, Finish3DParams, FinishPattern, GapLink,
};
use camcraft_motion::geometry::{Point3, Triangle};

const R: f64 = 3.0;
const TOP: f64 = 10.0;
const STEP: f64 = 2.0;
const OP_FEED: f64 = 800.0;
const PASS_FEED: f64 = 250.0;
const UNCOVERED: &str = "boundary pass does not cover the edge of the cut region";

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn quad(out: &mut Vec<Triangle>, p: [Point3; 4]) {
    out.push(Triangle::new(p[0], p[1], p[2]));
    out.push(Triangle::new(p[0], p[2], p[3]));
}

/// A closed prism: the polygon `ring` (counterclockwise) from z 0 to `TOP`.
fn prism(ring: &[(f64, f64)]) -> Vec<Triangle> {
    let n = ring.len();
    let (cx, cy) = ring.iter().fold((0.0, 0.0), |(a, b), q| (a + q.0 / n as f64, b + q.1 / n as f64));
    let mut f = Vec::new();
    for i in 0..n {
        let ((ax, ay), (bx, by)) = (ring[i], ring[(i + 1) % n]);
        f.push(Triangle::new(p3(cx, cy, TOP), p3(ax, ay, TOP), p3(bx, by, TOP)));
        f.push(Triangle::new(p3(cx, cy, 0.0), p3(bx, by, 0.0), p3(ax, ay, 0.0)));
        quad(&mut f, [p3(ax, ay, 0.0), p3(bx, by, 0.0), p3(bx, by, TOP), p3(ax, ay, TOP)]);
    }
    f
}

/// The 20 x 20 x 10 mm block.
fn square() -> Vec<Triangle> {
    prism(&[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)])
}

/// A 20 mm disk, 10 mm high.
fn disk() -> Vec<Triangle> {
    let ring: Vec<(f64, f64)> = (0..96)
        .map(|i| {
            let a = f64::from(i) * std::f64::consts::TAU / 96.0;
            (10.0 + 10.0 * a.cos(), 10.0 + 10.0 * a.sin())
        })
        .collect();
    prism(&ring)
}

/// The block without its 10 x 10 mm corner at high x and high y, as two
/// boxes that share a wall.
fn ell() -> Vec<Triangle> {
    let mut f = prism(&[(0.0, 0.0), (20.0, 0.0), (20.0, 10.0), (0.0, 10.0)]);
    f.extend(prism(&[(0.0, 10.0), (10.0, 10.0), (10.0, 20.0), (0.0, 20.0)]));
    f
}

fn params(stepover: f64, climb: bool) -> Finish3DParams {
    Finish3DParams {
        gap_link: GapLink::Jump,
        pattern: FinishPattern::Parallel,
        stepover: Some(stepover),
        tool_diameter: 2.0 * R,
        tolerance: 0.05,
        chord_tolerance: None,
        clearance_z: 25.0,
        retract_z: None,
        top_z: TOP,
        bottom_z: 0.0,
        feed: OP_FEED,
        plunge_feed: 100.0,
        climb,
        ramp: false,
        min_step: None,
        ramp_angle: 45.0,
        entry_ramp: false,
        steep_stepover: None,
        pencil_reference: None,
        waterlines: false,
    }
}

fn cuts_at(m: &Move, f: f64) -> bool {
    m.kind == MoveKind::Feed && m.feed.is_some_and(|v| (v - f).abs() < 1e-9)
}

/// The XY length of the moves that cut at the boundary feed.
fn pass_length(t: &Toolpath) -> f64 {
    t.moves.iter().filter(|m| cuts_at(m, PASS_FEED)).map(|m| (m.to.x - m.from.x).hypot(m.to.y - m.from.y)).sum()
}

#[test]
fn a_square_cut_along_a_side_gets_the_pass_on_all_four_sides() {
    for angle in [0.0, 90.0] {
        let path = parallel_with_boundary(&square(), &params(STEP, true), angle, PASS_FEED)
            .unwrap_or_else(|e| panic!("{angle} degrees: {e}"));
        let len = pass_length(&path);
        assert!(len > 80.0 - 1e-6, "{angle} degrees: the pass cuts {len:.3} mm of the 80 mm edge");
        let first = path.moves.iter().position(|m| cuts_at(m, PASS_FEED)).expect("a pass move");
        assert!(!path.moves[..first].iter().any(|m| cuts_at(m, OP_FEED)), "{angle} degrees: a line before the pass");
        assert!(path.moves[first..].iter().any(|m| cuts_at(m, OP_FEED)), "{angle} degrees: no line after the pass");
        assert!(
            path.notes.iter().any(|n| n.contains("boundary pass") && n.contains("within one stepover of each line end")),
            "{angle} degrees: {:?}",
            path.notes
        );
    }
}

#[test]
fn a_turned_direction_is_refused_by_name() {
    // At 45 degrees the rectangle touches the square at its corners only:
    // the pass finds no ground, which is a refusal too and not a note.
    for (angle, why) in [(30.0, UNCOVERED), (45.0, "boundary pass found no ground to cut")] {
        let e = parallel_with_boundary(&square(), &params(STEP, true), angle, PASS_FEED)
            .expect_err("the rectangle around a turned raster is not the edge of the square");
        assert!(e.to_string().contains(why), "{angle} degrees: {e}");
        assert!(e.to_string().contains("turn the boundary pass off"), "{angle} degrees: {e}");
    }
}

#[test]
fn a_round_and_an_l_shaped_region_are_refused_by_name() {
    for (name, facets) in [("disk", disk()), ("L", ell())] {
        for angle in [0.0, 90.0] {
            let e = parallel_with_boundary(&facets, &params(STEP, true), angle, PASS_FEED)
                .expect_err("the rectangle around the lines is not the edge of this region");
            assert!(e.to_string().contains(UNCOVERED), "{name} at {angle} degrees: {e}");
        }
    }
}

#[test]
fn a_model_without_shallow_ground_is_refused_by_name() {
    // A pyramid with 80 degree faces: no shallow facet, so no raster line.
    let (h, a) = (10.0, 10.0 / 80f64.to_radians().tan());
    let (apex, base) = (p3(0.0, 0.0, h), [p3(-a, -a, 0.0), p3(a, -a, 0.0), p3(a, a, 0.0), p3(-a, a, 0.0)]);
    let facets: Vec<Triangle> = (0..4).map(|i| Triangle::new(base[i], base[(i + 1) % 4], apex)).collect();
    let mut p = params(STEP, true);
    p.waterlines = true;
    let e = parallel_with_boundary(&facets, &p, 0.0, PASS_FEED).expect_err("no raster, so no pass");
    assert!(e.to_string().contains("boundary pass has no raster to run around"), "{e}");
}

/// The block with a thin spike standing on its top near the corner at
/// (20, 0), where the first line starts: 1 x 1 mm at the foot, 6 mm
/// high, steep on every face.
fn spiked() -> Vec<Triangle> {
    let mut f = square();
    let (apex, base) =
        (p3(19.0, 1.0, TOP + 6.0), [p3(18.5, 0.5, TOP), p3(19.5, 0.5, TOP), p3(19.5, 1.5, TOP), p3(18.5, 1.5, TOP)]);
    f.extend((0..4).map(|i| Triangle::new(base[i], base[(i + 1) % 4], apex)));
    f
}

/// The spike keeps the ball off the corner, so the pass ends on one side
/// of it and the first line starts on the other. The straight link would
/// sweep the ball through the spike: the link retracts, and the note
/// names it. (A verdict forced to "clear" feeds through the spike.)
#[test]
fn the_link_to_the_first_line_retracts_where_a_spike_stands_in_the_way() {
    let spike = p3(19.0, 1.0, TOP);
    let mut seen = 0;
    for climb in [true, false] {
        let path = parallel_with_boundary(&spiked(), &params(4.0, climb), 0.0, PASS_FEED)
            .unwrap_or_else(|e| panic!("climb {climb}: {e}"));
        // The first line starts where the plain raster's first cut starts.
        let plain = parallel_with_angle(&spiked(), &params(4.0, climb), 0.0).expect("the plain raster");
        let flat = |m: &Move| (m.to.x - m.from.x).hypot(m.to.y - m.from.y);
        let start = plain.moves.iter().find(|m| cuts_at(m, OP_FEED) && flat(m) > 1e-6).expect("a plain line").from;
        let last = path.moves.iter().rposition(|m| cuts_at(m, PASS_FEED)).expect("a pass move");
        let line = (last + 1..path.moves.len())
            .find(|&i| {
                let q = path.moves[i].to;
                (q.x - start.x).hypot(q.y - start.y) < 1e-6 && (q.z - start.z).abs() < 1e-6
            })
            .map_or(last + 1, |i| i + 1);
        let end = path.moves[last].to;
        // The foot of the spike to the straight route between the two.
        let (dx, dy) = (start.x - end.x, start.y - end.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 { (((spike.x - end.x) * dx + (spike.y - end.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let gap = (spike.x - (end.x + dx * t)).hypot(spike.y - (end.y + dy * t));
        if l2.sqrt() < 1.0 || gap > R - 0.5 {
            continue; // this direction ends the pass at the first line: no route past the spike
        }
        seen += 1;
        assert!(
            path.notes.iter().any(|n| n.contains("the link to the first line retracts")),
            "climb {climb}: the note does not name the retract: {:?}",
            path.notes
        );
        let link = &path.moves[last + 1..line];
        assert!(link.iter().any(|m| m.kind == MoveKind::Rapid), "climb {climb}: the link does not retract: {link:?}");
        for m in link.iter().filter(|m| m.kind == MoveKind::Feed) {
            assert!(flat(m) < 1e-6, "climb {climb}: the link feeds across the top beside the spike: {m:?}");
        }
    }
    assert!(seen > 0, "no direction put the spike between the end of the pass and the first line");
}

/// #6683 review (Probe P1): a U-shaped block with a bottom notch
/// `[5, 15] x [0, 4]` keeps line 0 surviving at the outer corners while
/// exposing interior line `y = 6` across the notch. The exposed edge is
/// refused by name.
#[test]
fn a_u_shaped_notched_block_is_refused_by_name() {
    let mut u = prism(&[(0.0, 0.0), (5.0, 0.0), (5.0, 20.0), (0.0, 20.0)]);
    u.extend(prism(&[(15.0, 0.0), (20.0, 0.0), (20.0, 20.0), (15.0, 20.0)]));
    u.extend(prism(&[(5.0, 4.0), (15.0, 4.0), (15.0, 20.0), (5.0, 20.0)]));
    let e = parallel_with_boundary(&u, &params(STEP, true), 0.0, PASS_FEED)
        .expect_err("notched outer edge exposes an interior line");
    assert!(e.to_string().contains(UNCOVERED), "{e}");
}

/// #6683 review (Probe P2b): a clip leaving a vertical pass segment
/// while removing all raster lines must refuse explicitly, never fail open.
#[test]
fn an_empty_raster_clip_sliver_is_refused_by_name() {
    let (_, plan) = parallel_with_boundary_plan(&square(), &params(STEP, true), 0.0, PASS_FEED).expect("square plan");
    let keep = |a: Point2, b: Point2| -> Vec<(Point2, Point2)> {
        // Vertical sliver along x = 0 between y = 0.3 and y = 1.7 (misses lines at y = 0, 2, ...).
        if a.x.abs() < 1e-6 && b.x.abs() < 1e-6 {
            let (lo, hi) = (a.y.min(b.y).max(0.3), a.y.max(b.y).min(1.7));
            if hi > lo + 1e-6 {
                return vec![(Point2::new(0.0, lo), Point2::new(0.0, hi))];
            }
        }
        Vec::new()
    };
    let why = plan.uncovered_within(&keep).expect("empty raster after clip must refuse");
    assert!(why.contains("boundary pass") && why.contains("turn the boundary pass off"), "{why}");
}
