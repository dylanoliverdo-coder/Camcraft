//! #9769, the pre-read of PR #9812: what a leaning cut clears is never larger
//! than what the real tool cut, for an arc, for a turn that can go two ways
//! round and for a cutter that is not known; and the reading of one point
//! stays cheap. Provenance: our own synthetic cuts, each compared with the real
//! capped cylinder at sampled places of the real motion; no vendor material.

use super::super::rapid_stack_lean_sweep::READS;
use super::super::tilt_band::line_span;
use super::super::midpose;
use super::super::probe::Cutter;
use super::*;
use crate::cl::{ArcMove, ArcPlane, Move, angles_to_axis};
use crate::tools::ToolGeom;

const TOOL: ToolGeom =
    ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len: 20.0, shank_radius: 3.0, shank_len: 2.0, holder_radius: 4.0, holder_len: 4.0 };

fn cuts_of(moves: Vec<Move>, cutter: Option<Cutter>, gouge_tol: f64) -> LeaningCuts {
    cuts_with(moves, cutter, gouge_tol, 0.0, 0.0)
}

/// [`cuts_of`] under a model excess, each cut read together with the `round` mm about it.
fn cuts_with(moves: Vec<Move>, cutter: Option<Cutter>, gouge_tol: f64, model_excess: f64, round: f64) -> LeaningCuts {
    let path = Toolpath::new(moves);
    let cx = VerifyContext { tool: &TOOL, cutter, mode: Mode::Boundary, stock_top_z: 30.0, gouge_tol, z_tol: 1e-3, model_excess, ..Default::default() };
    LeaningCuts::new(&path, &midpose::poses(&path), &cx, round)
}

fn b(deg: f64) -> [f64; 3] {
    angles_to_axis([0.0, deg, 0.0]).expect("axis")
}

fn feed(from: (f64, f64, f64), to: (f64, f64, f64), axis: [f64; 3]) -> Move {
    let p = |(x, y, z): (f64, f64, f64)| Point3::new(x, y, z);
    Move { rotary: None, kind: MoveKind::Feed, from: p(from), to: p(to), feed: None, arc: None, axis: Some(axis) }
}

/// Whether the cuts before the end of the path clear the point `(x, y, z)`.
fn clears(cuts: &LeaningCuts, (x, y, z): (f64, f64, f64)) -> bool {
    cuts.covers_bands(Point2::new(x, y), usize::MAX, [(z, z + 1e-6)].into_iter(), None, 0.0, 0.0, 100.0)
}

/// A quarter arc about the origin at `radius`, held at B `lean`.
fn quarter(radius: f64, lean: f64) -> Move {
    let arc = ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy };
    Move { arc: Some(arc), ..feed((radius, 0.0, 10.0), (0.0, radius, 10.0), b(lean)) }
}

/// The farthest (mm) that a point which `cuts` clears stands outside the real sweep
/// of the flutes, whose tip and axis at `t` of the move are `place(t)`. The points
/// are up to 0.1 mm outside the flutes all round them, along the whole move.
fn over_clear(cuts: &LeaningCuts, place: &dyn Fn(f64) -> ((f64, f64, f64), [f64; 3]), points: usize) -> f64 {
    let mut seed = 0x9769u64;
    let mut next = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 11) as f64) / ((1u64 << 53) as f64)
    };
    let mut worst = 0.0f64;
    for _ in 0..points {
        let (tip, a) = place(next());
        // Two unit vectors square to the axis, which has no part along Y.
        let (u, v) = ([a[2], 0.0, -a[0]], [0.0, 1.0, 0.0]);
        let (sin, cos) = (std::f64::consts::TAU * next()).sin_cos();
        let (s, r) = (TOOL.flute_len * next(), TOOL.radius + 0.1 * next());
        let at = |k: usize| s * a[k] + r * (cos * u[k] + sin * v[k]);
        let p = (tip.0 + at(0), tip.1 + at(1), tip.2 + at(2));
        if clears(cuts, p) {
            worst = worst.max(real_gap(p, place));
        }
    }
    worst
}

/// How far (mm) `p` is outside the flutes at the nearest of many places of the real move.
fn real_gap(p: (f64, f64, f64), place: &dyn Fn(f64) -> ((f64, f64, f64), [f64; 3])) -> f64 {
    let gap = |k: i32| {
        let (tip, a) = place(f64::from(k) / 4000.0);
        let d = [p.0 - tip.0, p.1 - tip.1, p.2 - tip.2];
        let s = d[0] * a[0] + d[1] * a[1] + d[2] * a[2];
        let out = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2] - s * s).max(0.0).sqrt() - TOOL.radius;
        out.max(-s).max(s - TOOL.flute_len)
    };
    (0..=4000).map(gap).fold(f64::INFINITY, f64::min).max(0.0)
}

/// Finding 1: the chords of an arc stand up to the gouge tolerance off it, and
/// no point past the real kerf is clear, on a chord or at the end of a step.
#[test]
fn an_arc_never_clears_more_than_the_real_cut() {
    for tol in [0.01, 0.05, 0.1] {
        let cuts = cuts_of(vec![quarter(20.0, 45.0)], Some(Cutter::flat(&TOOL)), tol);
        let on_arc = |t: f64| {
            let (sin, cos) = (std::f64::consts::FRAC_PI_2 * t).sin_cos();
            ((20.0 * cos, 20.0 * sin, 10.0), b(45.0))
        };
        let over = over_clear(&cuts, &on_arc, 6000);
        assert!(over <= 1e-4, "gouge tolerance {tol}: {over} mm past the real cut read as clear");
        // The kerf itself is still air: 0.25 mm in from its wall all along the arc.
        let a = b(45.0);
        for k in 1..60 {
            let th = std::f64::consts::FRAC_PI_2 * f64::from(k) / 60.0;
            let p = (20.0 * th.cos() + 11.0 * a[0], 20.0 * th.sin() + 11.0 * a[1], 10.0 + 11.0 * a[2]);
            assert!(clears(&cuts, p), "the axis of the tool on the real arc, place {k}");
        }
    }
}

/// The tool of a turn stands off the one pose of each piece by the swing of the pose.
/// The same on an arc, where the two errors add up.
#[test]
fn a_turning_cut_never_clears_more_than_the_real_cut() {
    let lean = |t: f64| b(40.0 + 10.0 * t);
    let line = feed((0.0, -1.0, 10.0), (0.0, 1.0, 10.0), b(50.0));
    let start = feed((0.0, -1.0, 10.0), (0.0, -1.0, 10.0), b(40.0));
    let cuts = cuts_of(vec![start, line], Some(Cutter::flat(&TOOL)), 0.01);
    let over = over_clear(&cuts, &|t| ((0.0, -1.0 + 2.0 * t, 10.0), lean(t)), 6000);
    assert!(over <= 1e-4, "a straight feed: {over} mm past the real cut read as clear");
    let start = feed((5.0, 0.0, 10.0), (5.0, 0.0, 10.0), b(40.0));
    let round = Move { axis: Some(b(50.0)), ..quarter(5.0, 50.0) };
    let cuts = cuts_of(vec![start, round], Some(Cutter::flat(&TOOL)), 0.1);
    let on_arc = |t: f64| {
        let (sin, cos) = (std::f64::consts::FRAC_PI_2 * t).sin_cos();
        ((5.0 * cos, 5.0 * sin, 10.0), lean(t))
    };
    let over = over_clear(&cuts, &on_arc, 6000);
    assert!(over <= 1e-4, "an arc: {over} mm past the real cut read as clear");
}

/// Finding 1, the limit of the chord count: past it the chords are farther off
/// the arc than the tolerance, so the arc clears its two ends alone.
#[test]
fn an_arc_at_the_limit_of_its_chords_clears_its_ends_alone() {
    let cuts = cuts_of(vec![quarter(20_000.0, 45.0)], Some(Cutter::flat(&TOOL)), 1e-4);
    let a = b(45.0);
    let on = |x: f64, y: f64| (x + 11.0 * a[0], y, 10.0 + 11.0 * a[2]);
    assert!(clears(&cuts, on(20_000.0, 0.0)) && clears(&cuts, on(0.0, 20_000.0)), "the ends");
    let mid = 20_000.0 * std::f64::consts::FRAC_1_SQRT_2;
    assert!(!clears(&cuts, on(mid, mid)), "between them the chords prove nothing");
}

/// Finding 2: from B 170 to B -170 a machine can go 340 degrees through the
/// upright or 20 degrees under the tip. The cut clears what it cut on each way:
/// its two ends. The same for a half turn between two Y walls, which B hides.
#[test]
fn a_cut_that_can_turn_two_ways_clears_its_ends_alone() {
    let at = (0.0, 0.0, 10.0);
    let ends = [(b(170.0), b(-170.0)), (b(90.0), b(-90.0)), ([0.0, 1.0, 0.0], [0.0, -1.0, 0.0])];
    for (from, to) in ends {
        let cuts = cuts_of(vec![feed(at, at, from), feed(at, at, to)], Some(Cutter::flat(&TOOL)), 0.01);
        for a in [from, to] {
            assert!(clears(&cuts, (11.0 * a[0], 11.0 * a[1], 10.0 + 11.0 * a[2])), "the end {a:?} of {from:?} to {to:?}");
        }
        assert!(!clears(&cuts, (0.0, 0.0, 25.0)), "15 mm over the tip, {from:?} to {to:?}: only one way goes there");
    }
    // One way round: the metal over the tip is cut.
    let cuts = cuts_of(vec![feed(at, at, b(80.0)), feed(at, at, b(-80.0))], Some(Cutter::flat(&TOOL)), 0.01);
    assert!(clears(&cuts, (0.0, 0.0, 25.0)), "160 degrees go through the upright");
}

/// Finding 4: the square cylinder that stands in for a cutter which is not the
/// one of the tool geometry is larger than the real cutter, so it clears nothing.
#[test]
fn a_cutter_that_is_not_known_clears_nothing() {
    let cut = || vec![feed((0.0, -10.0, 10.0), (0.0, 10.0, 10.0), b(45.0))];
    let ball = Cutter { corner_r: TOOL.radius, ..Cutter::flat(&TOOL) };
    assert!(!cuts_of(cut(), Some(ball), 0.01).is_empty(), "a ball of the tool geometry");
    assert!(cuts_of(cut(), None, 0.01).is_empty(), "no cutter");
    assert!(cuts_of(cut(), Some(Cutter { flute_len: 19.0, ..ball }), 0.01).is_empty(), "a cutter of a different length");
}

/// Finding 3: a clear point under many turning feeds stops when the band is
/// covered. The count of cylinder and ball readings is the cost, on each host.
#[test]
fn a_covered_point_reads_few_of_the_cuts_over_it() {
    // Rows 0.3 mm apart, 1 mm feeds, the lean moving between 40 and 50 degrees.
    let mut moves = Vec::new();
    for row in 0..60 {
        let x = -9.0 + 0.3 * f64::from(row);
        for k in 0..18 {
            let y = -9.0 + f64::from(k);
            moves.push(feed((x, y, 10.0), (x, y + 1.0, 10.0), b(if k % 2 == 0 { 40.0 } else { 50.0 })));
        }
    }
    let cuts = cuts_of(moves, Some(Cutter::flat(&TOOL)), 0.01);
    let (mut most, mut points) = (0, 0);
    for ix in 0..9 {
        for iy in 0..9 {
            let q = Point2::new(3.0 + 0.5 * f64::from(ix), -4.0 + f64::from(iy));
            // The band of a tool that stands at 45 degrees in the swath.
            let Some((lo, hi)) = line_span(&b(45.0), 6.0, 2.0, 8.0, q.x + 4.0, 0.0) else { continue };
            READS.with(|r| r.set(0));
            assert!(cuts.covers_bands(q, usize::MAX, [(10.0 + lo, 10.0 + hi)].into_iter(), None, 0.0, 1e-3, 100.0), "{q:?} is in the swath");
            most = most.max(READS.with(std::cell::Cell::get));
            points += 1;
        }
    }
    assert!(points >= 40, "{points} points");
    // Reading each cut to its exact span first took 492,360 here.
    assert!(most <= 10_000, "{most} readings for one point");
}

/// The review of PR #9812: a long diagonal cut goes into the cells along it and not into
/// each cell of its box, and no cell that it touches is left out.
#[test]
fn a_diagonal_cut_is_in_the_cells_along_it_alone() {
    let ball = Cutter { corner_r: TOOL.radius, ..Cutter::flat(&TOOL) };
    let axes = [[0.0, 45.0, 0.0], [40.0, 0.0, 0.0], [-30.0, 60.0, 0.0], [20.0, -120.0, 0.0]].map(|abc| angles_to_axis(abc).expect("axis"));
    let ways = [((0.0, 0.0), (300.0, 300.0)), ((300.0, 0.0), (0.0, 300.0)), ((0.0, 0.0), (300.0, 40.0)), ((0.0, 0.0), (15.0, 300.0)), ((0.0, 0.0), (300.0, 0.0)), ((0.0, 0.0), (0.0, 0.0))];
    for (cutter, axis) in [Cutter::flat(&TOOL), ball].into_iter().flat_map(|c| axes.map(|a| (c, a))) {
        for (from, to) in ways {
            let cuts = cuts_of(vec![feed((from.0, from.1, 10.0), (to.0, to.1, 10.0), axis)], Some(cutter), 0.01);
            let entries: usize = cuts.cells.iter().map(Vec::len).sum();
            // The box of the first way has more than 2,500 cells.
            assert!(entries <= 600, "{entries} cells, {from:?} to {to:?}, {axis:?}");
            // Places on the skin of the real tool, a hair inside it: the two ends of the
            // flutes, and the widest circle of the ball.
            let [ax, ay, az] = axis;
            let h = ax.hypot(ay);
            let (u, v) = ((-ay / h, ax / h), (-az * ax / h, -az * ay / h));
            let r = TOOL.radius * (1.0 - 1e-9);
            for (t, k) in (0..=600).flat_map(|t| (0..24).map(move |k| (f64::from(t) / 600.0, k))) {
                let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / 24.0).sin_cos();
                let tip = (from.0 + t * (to.0 - from.0), from.1 + t * (to.1 - from.1));
                let round = (r * (cos * u.0 + sin * v.0), r * (cos * u.1 + sin * v.1));
                let up = if cutter.corner_r > 0.0 { TOOL.radius } else { 0.0 };
                let mut on = vec![(up, round), (TOOL.flute_len, round)];
                if cutter.corner_r > 0.0 {
                    on.push((up, (r * cos, r * sin)));
                }
                for (s, d) in on {
                    let q = Point2::new(tip.0 + s * ax + d.0, tip.1 + s * ay + d.1);
                    assert!(cuts.at(q).contains(&0), "{q:?} is under the cut {from:?} to {to:?}, {axis:?}");
                }
            }
        }
    }
}

/// #9395 on the index of #9812: a bull nose and a point reach under their cylinder, and a
/// reader can grow a cut by the model excess. No cell that it touches so is left out.
#[test]
fn the_index_holds_the_tip_and_the_model_excess() {
    // The radius at the tip: a flat of 2 mm, and a point 8.2 mm under its cylinder.
    let bull = (Cutter { corner_r: 1.0, ..Cutter::flat(&TOOL) }, 2.0);
    let point = (Cutter { tip_angle: 40.0, ..Cutter::flat(&TOOL) }, 0.0);
    let excess = 1.5;
    let axes = [[0.0, 45.0, 0.0], [40.0, 0.0, 0.0], [-30.0, 60.0, 0.0]].map(|abc| angles_to_axis(abc).expect("axis"));
    for ((cutter, tip_r), axis) in [bull, point].into_iter().flat_map(|c| axes.map(|a| (c, a))) {
        for to in [(300.0, 300.0), (300.0, 40.0), (15.0, 300.0)] {
            let cuts = cuts_with(vec![feed((0.0, 0.0, 10.0), (to.0, to.1, 10.0), axis)], Some(cutter), 0.01, excess, 0.0);
            assert!(!cuts.is_empty());
            let [ax, ay, az] = axis;
            let h = ax.hypot(ay);
            let (u, v) = ((-ay / h, ax / h), (-az * ax / h, -az * ay / h));
            for (t, k) in (0..=600).flat_map(|t| (0..24).map(move |k| (f64::from(t) / 600.0, k))) {
                let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / 24.0).sin_cos();
                for (s, r) in [(0.0, tip_r + excess), (TOOL.flute_len, TOOL.radius + excess)] {
                    let r = r * (1.0 - 1e-9);
                    let q = Point2::new(t * to.0 + s * ax + r * (cos * u.0 + sin * v.0), t * to.1 + s * ay + r * (cos * u.1 + sin * v.1));
                    assert!(cuts.at(q).contains(&0), "{q:?} is under the cut to {to:?}, {axis:?}");
                }
            }
        }
    }
}

/// #9395 with the half cell of #9812: a cut that must hold the metal round a point too gives
/// no credit for the tip of a bull nose, which is read whole.
#[test]
fn a_cut_with_a_round_gives_no_credit_at_its_skin_under_a_bull_nose() {
    let bull = Cutter { corner_r: 1.0, ..Cutter::flat(&TOOL) };
    let a = b(45.0);
    // On the axis of the tool, `s` mm up from its tip.
    let on = |s: f64| (s * a[0], 0.0, 10.0 + s * a[2]);
    let cuts = |round: f64| cuts_with(vec![feed((0.0, -10.0, 10.0), (0.0, 10.0, 10.0), a)], Some(bull), 0.01, 0.0, round);
    assert!(clears(&cuts(0.0), on(0.2)), "the bull nose cut it");
    assert!(!clears(&cuts(0.5), on(0.2)), "metal stands 0.2 mm under it");
    assert!(clears(&cuts(0.5), on(5.0)), "far from the skin");
}
