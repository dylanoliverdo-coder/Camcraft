//! The covering read (#9351) against points of a stock that are worked out
//! here: the corners and the edges of a stepped block, in many turns.
//! Provenance: our own made-up block.

use super::super::carried::CarriedStock;
use super::super::carry::Body;
use super::super::carry_side::CarryTurn;
use super::super::cut::SimOp;
use super::super::dexel::Dexel;
use super::{TiltRead, cells_under, spread};
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;

type M = [[f64; 3]; 3];

const LO: [f64; 3] = [0.0; 3];
const HI: [f64; 3] = [24.0, 18.0, 14.0];
/// The step: the block is cut to this height from this X on.
const STEP: (f64, f64) = (15.0, 8.0);

fn times(a: M, b: M) -> M {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

fn about(axis: usize, deg: f64) -> M {
    let (s, c) = deg.to_radians().sin_cos();
    match axis {
        0 => [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]],
        1 => [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]],
        _ => [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]],
    }
}

fn turn(r: M) -> CarryTurn {
    CarryTurn::from_matrix(r, [0.31, -0.17, 0.0]).expect("a rigid turn")
}

/// The stepped block on cells of `cell`, with no record of its cuts.
fn stepped(cell: f64) -> Body {
    let mut dex = Dexel::block(LO[0], LO[1], HI[0], HI[1], HI[2], cell).expect("block");
    for k in 0..dex.nx * dex.ny {
        if dex.center(k % dex.nx, 0).x > STEP.0 {
            dex.set(k, STEP.1);
        }
    }
    Body::on_floor(dex, LO[2])
}

/// The whole block, read exactly: it keeps its record.
fn block(cell: f64) -> Body {
    Body::on_floor(Dexel::block(LO[0], LO[1], HI[0], HI[1], HI[2], cell).expect("block"), LO[2])
}

/// A cutter by its ball, its cone and its corner radius.
type Tip = (bool, Option<f64>, Option<f64>);
const FLAT: Tip = (false, None, None);

/// The whole block cut by one tool of 12 mm along `lines`: it keeps its record.
fn cut(lines: &[[[f64; 3]; 2]], tip: Tip) -> Body {
    cut_in(block(0.75), lines, tip)
}

/// The whole block as a stock from a mesh, with the middle of its top `up` higher.
fn meshed(up: f64) -> Body {
    let mut mesh = crate::geometry::cube(Point3::new(LO[0], LO[1], LO[2]), Point3::new(HI[0], HI[1], HI[2])).facets.to_vec();
    if up > 0.0 {
        // The top as a tent: four slanted facets in place of two level ones.
        mesh.retain(|t| [t.a, t.b, t.c].iter().any(|p| p.z < HI[2]));
        let tip = Point3::new(12.0, 9.0, HI[2] + up);
        let ring = [(LO[0], LO[1]), (HI[0], LO[1]), (HI[0], HI[1]), (LO[0], HI[1])].map(|(x, y)| Point3::new(x, y, HI[2]));
        mesh.extend((0..4).map(|i| crate::geometry::Triangle::new(ring[i], ring[(i + 1) % 4], tip)));
    }
    let dex = Dexel::block(LO[0], LO[1], HI[0], HI[1], HI[2] + up, 0.75).expect("block");
    let made = Body::on_mesh(dex, &mesh);
    assert!(made.dex.history.as_ref().is_some_and(|h| h.mesh.is_some()), "a closed mesh");
    made
}

/// `made` cut by one tool of 12 mm along `lines`.
fn cut_in(mut made: Body, lines: &[[[f64; 3]; 2]], (ball, cone, corner): Tip) -> Body {
    let at = |p: [f64; 3]| Point3::new(p[0], p[1], p[2]);
    let moves: Vec<Move> = lines.iter().map(|[a, b]| Move::new(MoveKind::Feed, at(*a), at(*b), Some(300.0))).collect();
    super::super::cut::simulate(&mut made.dex, &[SimOp { moves: &moves, radius: 6.0, ball, cone, corner }]).expect("the cut");
    made
}

/// Points on each edge of the box `lo..hi`, just inside it.
fn edges(lo: [f64; 3], hi: [f64; 3]) -> Vec<Point3> {
    let mut out = Vec::new();
    for axis in 0..3 {
        for side in 0..4 {
            for i in 0..=60 {
                let mut p = [0.0; 3];
                p[axis] = lo[axis] + (hi[axis] - lo[axis]) * f64::from(i) / 60.0;
                for (bit, j) in [(1, (axis + 1) % 3), (2, (axis + 2) % 3)] {
                    p[j] = if side & bit == 0 { lo[j] } else { hi[j] };
                }
                out.push(Point3::new(p[0], p[1], p[2]));
            }
        }
    }
    out
}

fn body(stock: CarriedStock) -> Body {
    stock.into_body().expect("a body")
}

/// How far the worst of `points` stands outside the column of its cell, over
/// its top or under its floor, or past the last column; infinite where the
/// column holds nothing.
fn outside(body: &Body, t: &CarryTurn, points: &[Point3]) -> f64 {
    let d = &body.dex;
    let cell = |v: f64, o: f64, n: usize| (((v - o) / d.cell).floor().max(0.0) as usize).min(n - 1);
    let past = |v: f64, o: f64, n: usize| (o - v).max(v - (o + n as f64 * d.cell));
    points
        .iter()
        .map(|p| t.apply(*p))
        .map(|p| {
            let k = cell(p.x, d.x0, d.nx) + cell(p.y, d.y0, d.ny) * d.nx;
            let wide = past(p.x, d.x0, d.nx).max(past(p.y, d.y0, d.ny));
            if body.empty_at(k) { f64::INFINITY } else { (p.z - d.top_at(k)).max(body.floor_at(k) - p.z).max(wide) }
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Turns about one, two and three axes.
fn turns() -> Vec<M> {
    let mut out = Vec::new();
    for a in [3.0, 17.0, 30.0, 45.0, 60.0, 88.0, 135.0] {
        out.extend([about(0, a), about(1, a), about(2, a)]);
        for b in [11.0, 35.0, 48.0, 77.0] {
            out.push(times(about(1, b), about(0, a)));
            out.push(times(about(0, b), about(2, a)));
            out.push(times(about(2, 29.0), times(about(1, b), about(0, a))));
        }
    }
    out
}

/// No point of the stock stands outside its column, and the exact read, which
/// the display keeps, does fall short in the same turns.
#[test]
fn a_covering_read_holds_each_edge_of_the_stock() {
    let mut points = edges(LO, HI);
    let whole = points.clone();
    points.retain(|p| p.x <= STEP.0 || p.z <= STEP.1);
    points.extend(edges(LO, [STEP.0, HI[1], HI[2]]));
    points.extend(edges([STEP.0, LO[1], LO[2]], [HI[0], HI[1], STEP.1]));
    let mut short = 0.0_f64;
    for r in turns() {
        let t = turn(r);
        for (made, points) in [(block(0.75), &whole), (stepped(0.75), &points), (stepped(0.6), &points)] {
            let stock = || CarriedStock::Column(made.clone());
            let over = body(stock().carry_read(&t, TiltRead::Covering).expect("covering"));
            let out = outside(&over, &t, points);
            assert!(out <= 1e-6, "{r:?}: the stock stands {out} outside the covering read");
            let exact = outside(&body(stock().carry_read(&t, TiltRead::Exact).expect("exact")), &t, points);
            short = short.max(if exact.is_finite() { exact } else { 0.0 });
        }
    }
    assert!(short > 0.2, "the exact read falls short by {short}");
}

/// Row 1 of the issue in small: at 30 degrees the highest edge stands over
/// the exact read, and the covering read is less than one cell over it.
#[test]
fn the_highest_edge_at_30_degrees_is_held() {
    let t = turn(about(0, 30.0));
    let top = |read| {
        let b = body(CarriedStock::Column(block(0.75)).carry_read(&t, read).expect("carry"));
        b.bounds().expect("bounds").1.z
    };
    let real = edges(LO, HI).iter().map(|p| t.apply(*p).z).fold(f64::NEG_INFINITY, f64::max);
    let (exact, over) = (top(TiltRead::Exact), top(TiltRead::Covering));
    assert!(exact < real - 0.05, "the exact read {exact} is under the edge {real}");
    assert!(over >= real && over < real + 0.75, "the covering read {over}, the edge {real}");
}

/// A turn about the tool axis tilts no level face: no height changes. A stock from
/// a mesh with level and upright facets is the same (a pin of #9373).
#[test]
fn a_turn_about_the_tool_axis_raises_nothing() {
    // One level pass along Y, up to the step.
    let x = STEP.0 + 6.0;
    for made in [block(0.75), meshed(0.0)] {
        let made = cut_in(made, &[[[x, -8.0, STEP.1], [x, 26.0, STEP.1]]], FLAT);
        let over = body(CarriedStock::Column(made).carry_read(&turn(about(2, 30.0)), TiltRead::Covering).expect("carry"));
        let heights: Vec<f64> = (0..over.dex.nx * over.dex.ny).filter(|k| !over.empty_at(*k)).map(|k| over.dex.top_at(k)).collect();
        assert!(heights.iter().all(|z| (z - HI[2]).abs() < 1e-9 || (z - STEP.1).abs() < 1e-9), "{heights:?}");
    }
}

/// The column hull stands in where the record cannot be read along a slanted line.
/// The small bound is not proven for it, so the margin is the one for any turn,
/// also for a body with level faces.
#[test]
fn the_column_hull_takes_the_bound_for_any_turn() {
    let t = turn(about(0, 3.0));
    let CarryTurn::Tilted(tilt) = &t else { panic!("a tilted turn") };
    let small = 1.7071 * 3.0_f64.to_radians().tan();
    for (made, exact, cells) in [(block(0.75), true, small), (meshed(0.0), false, 1.5_f64.sqrt())] {
        assert!(made.level_faced());
        let (seen, was) = made.tilted_and_exact(tilt).expect("carry");
        assert_eq!(was, exact);
        let top = |b: &Body| b.bounds().expect("bounds").1.z;
        let over = body(CarriedStock::Column(made).carry_read(&t, TiltRead::Covering).expect("carry"));
        let margin = (top(&over) - top(&seen)) / 0.75;
        assert!((margin - cells).abs() < 1e-4, "read exactly {exact}: a margin of {margin} cells, and {cells} is right");
    }
}

/// Turned back, the part stands no higher than it did before the tilt.
#[test]
fn a_part_that_is_turned_back_is_as_tight_as_before() {
    let there = CarryTurn::from_matrix(about(0, 30.0), [0.0; 3]).expect("a turn");
    let back = CarryTurn::from_matrix(about(0, -30.0), [0.0; 3]).expect("a turn");
    let was = stepped(0.75);
    let home = CarriedStock::Column(was.clone())
        .carry_read(&there, TiltRead::Covering)
        .and_then(|s| s.carry_read(&back, TiltRead::Covering))
        .expect("there and back");
    let home = body(home);
    let mut columns = 0;
    for k in (0..home.dex.nx * home.dex.ny).filter(|k| !home.empty_at(*k)) {
        let c = home.dex.center(k % home.dex.nx, k / home.dex.nx);
        let top = if c.x > STEP.0 + 0.75 { STEP.1 } else { HI[2] };
        assert!(home.dex.top_at(k) <= top + 1e-6, "at {c:?} the top is {}", home.dex.top_at(k));
        columns += 1;
    }
    assert!(columns > 500, "{columns} columns");
}

/// The other turns have no covering read: they are carried as before.
#[test]
fn a_quarter_turn_is_the_same_in_both_reads() {
    for r in [about(0, 90.0), about(0, 180.0), about(2, 90.0)] {
        // The rows of a quarter turn, without the rounding of the sine.
        let t = turn(r.map(|row| row.map(f64::round)));
        let read = |read| body(CarriedStock::Column(stepped(0.75)).carry_read(&t, read).expect("carry"));
        let (a, b) = (read(TiltRead::Exact), read(TiltRead::Covering));
        assert!((0..a.dex.nx * a.dex.ny).all(|k| a.dex.top_at(k) == b.dex.top_at(k) && a.floor_at(k) == b.floor_at(k)));
    }
}

/// Two turns, one after the other: the second one is small, and the body leans
/// when it comes to it. No point of the stock stands outside its column.
#[test]
fn a_small_turn_of_a_body_that_leans_is_covered_too() {
    let points = edges(LO, HI);
    for (a, b) in [(45.0, 3.0), (30.0, 5.0), (62.0, 2.0)] {
        let (one, two) = (turn(about(0, a)), turn(about(1, b)));
        let first = CarriedStock::Column(block(0.75)).carry_read(&one, TiltRead::Covering).expect("the first turn");
        let over = body(first.carry_read(&two, TiltRead::Covering).expect("the second turn"));
        let moved: Vec<Point3> = points.iter().map(|p| one.apply(*p)).collect();
        let out = outside(&over, &two, &moved);
        assert!(out <= 1e-6, "{a} and {b}: the stock stands {out} outside the covering read");
    }
}

/// A ridge between two passes of a cone or of a ball has no level face at its
/// top, so the small bound is too small for it, also in a turn about the tool
/// axis. The passes move in steps inside one cell, so that the ridge stands at
/// each place between two centre lines. A body with no record is held too.
#[test]
fn a_ridge_between_two_slanted_cuts_is_held() {
    // The tool, the half of the pitch, and the ridge over the floor.
    let ball = |half: f64| 6.0 - (36.0 - half * half).sqrt();
    let tools: [(&str, Tip, f64, f64); 3] = [
        ("a cone of 90 degrees", (false, Some(1.0), None), 3.0, 3.0),
        ("a coarse ball", (true, None, None), 4.25, ball(4.25)),
        ("a fine ball", (true, None, None), 1.5, ball(1.5)),
    ];
    let turns = [(0, 1.0), (0, 3.0), (0, 10.0), (1, 3.0), (2, 5.0), (2, 30.0)];
    let (mut bad, mut short) = (Vec::new(), 0.0_f64);
    for (tool, tip, half, over) in tools {
        for step in 0..8 {
            let y = 9.0 + 0.75 * f64::from(step) / 8.0;
            let floor = 8.0;
            let pass = |y: f64| [[-8.0, y, floor], [32.0, y, floor]];
            let made = cut(&[pass(y - half), pass(y + half)], tip);
            let mut unrecorded = made.clone();
            unrecorded.dex.history = None;
            let ridge: Vec<Point3> = (0..=80).map(|i| Point3::new(2.0 + 0.25 * f64::from(i), y, floor + over - 1e-6)).collect();
            for (axis, deg) in turns {
                let t = turn(about(axis, deg));
                for (made, record) in [(&made, true), (&unrecorded, false)] {
                    let read = |read| outside(&body(CarriedStock::Column(made.clone()).carry_read(&t, read).expect("carry")), &t, &ridge);
                    let out = read(TiltRead::Covering);
                    if out > 1e-6 {
                        bad.push(format!("{tool} at Y{y}, axis {axis} by {deg}, a record {record}: {out} mm over the read"));
                    }
                    short = short.max(read(TiltRead::Exact));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    assert!(short > 0.2, "the exact read falls short by {short}");
}

/// Which bodies have only level and upright faces.
#[test]
fn only_a_record_of_level_cuts_proves_level_faces() {
    let level = [[2.0, 9.0, 8.0], [20.0, 9.0, 8.0]];
    let plunge = [[9.0, 9.0, 20.0], [9.0, 9.0, 8.0]];
    let ramp = [[2.0, 9.0, 14.0], [20.0, 9.0, 13.0]];
    let mut dropped = cut(&[level], FLAT);
    dropped.dex.drop_cut_records();
    let side = body(CarriedStock::Column(cut(&[level], FLAT)).carry_through(&turn(about(0, 90.0).map(|r| r.map(f64::round)))).expect("a side turn"));
    let rows = [
        ("the uncut block", block(0.75), true),
        ("a level pass and a plunge", cut(&[level, plunge], FLAT), true),
        ("a ramp", cut(&[ramp], FLAT), false),
        ("a cone", cut(&[level], (false, Some(1.0), None)), false),
        ("a ball", cut(&[level], (true, None, None)), false),
        ("a corner radius", cut(&[level], (false, None, Some(1.0))), false),
        ("no record", stepped(0.75), false),
        ("a dropped record", dropped, false),
        ("a pass that lies on its side", side, false),
        ("a mesh with level and upright facets", cut_in(meshed(0.0), &[level], FLAT), true),
        ("that mesh, cut by a ball", cut_in(meshed(0.0), &[level], (true, None, None)), false),
        ("a mesh with a tent as its top", meshed(2.0), false),
    ];
    for (what, made, want) in rows {
        assert_eq!(made.level_faced(), want, "{what}");
    }
}

/// The bound for a level face is not true for a face that slants already. The
/// margin of the first turn can hide that, so the rule has its own row.
#[test]
fn a_body_that_leans_has_the_bound_for_any_turn() {
    let CarryTurn::Tilted(small) = turn(about(1, 3.0)) else { panic!("a tilted turn") };
    assert!((cells_under(&small, true) - 1.7071 * 3.0_f64.to_radians().tan()).abs() < 1e-4);
    assert_eq!(cells_under(&small, false), 1.5_f64.sqrt());
    let once = body(CarriedStock::Column(block(0.75)).carry_read(&turn(about(0, 30.0)), TiltRead::Covering).expect("carry"));
    assert!(!once.level_faced());
}

/// The proof has the column up to two cells away along each axis.
#[test]
fn a_column_is_read_by_its_five_by_five_block() {
    let mut one = vec![0.0; 9 * 8];
    one[4 * 9 + 3] = 1.0;
    let wide = spread(one, [9, 8], f64::max);
    for (k, v) in wide.iter().enumerate() {
        let near = (k % 9).abs_diff(3) <= 2 && (k / 9).abs_diff(4) <= 2;
        assert_eq!(*v == 1.0, near, "column {k}");
    }
}
