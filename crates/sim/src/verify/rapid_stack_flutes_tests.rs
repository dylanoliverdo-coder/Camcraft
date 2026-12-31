//! Tests of the flutes in law (d7) (#9395): the rows of the issue and of its scope note, the real tip, and what a leaning feed cut; our own fixtures.

use super::super::super::rapid_stack::StandingStock;
use super::super::{leaning_stack_hits, leaning_stack_suspects};
use super::*;
use crate::cl::{Move, Toolpath};
use crate::geo2d::{Loop, Region};
use crate::geometry::{cube, Mesh};
use crate::tools::ToolGeom;
use crate::verify::{verify, Mode, Warning};

type P = (f64, f64, f64);

/// The issue's bar: X -5 to 25, Y -5 to 5, its top at Z 20, uncut.
fn bar() -> (Mesh, Region) {
    let p = Point2::new;
    let ring = Loop::new(vec![p(-5.0, -5.0), p(25.0, -5.0), p(25.0, 5.0), p(-5.0, 5.0)]).expect("loop");
    (cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(25.0, 5.0, 20.0)), Region::new(vec![ring]).expect("region"))
}

/// The issue's part, far under the slots: a post and a ledge up to Z 12, X 15.
fn part() -> Vec<crate::geometry::Triangle> {
    let mut f = cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 10.0)).facets.to_vec();
    f.extend(cube(Point3::new(-5.0, -5.0, 10.0), Point3::new(15.0, 5.0, 12.0)).facets.iter().cloned());
    f
}

/// The issue's cutter: flat, radius 3, a thin neck behind the flutes.
fn tool(flute_len: f64) -> ToolGeom {
    ToolGeom { radius: 3.0, nose_radius: 0.0, flute_len, shank_radius: 1.5, shank_len: 40.0, holder_radius: 1.5, holder_len: 10.0 }
}

fn cutter(corner_r: f64, tip_angle: f64, flute_len: f64) -> Cutter {
    Cutter { corner_r, tip_angle, ..Cutter::flat(&tool(flute_len)) }
}

/// The axis `deg` off the upright, toward +Y.
fn lean(deg: f64) -> Option<[f64; 3]> {
    Some([0.0, deg.to_radians().sin(), deg.to_radians().cos()])
}

fn go(kind: MoveKind, (a, b, c): P, (d, e, f): P, axis: Option<[f64; 3]>) -> Move {
    Move { rotary: None, kind, from: Point3::new(a, b, c), to: Point3::new(d, e, f), feed: None, arc: None, axis }
}

/// The findings on the last of `moves`, of `verify` and of this law after it.
fn last(moves: Vec<Move>, flute_len: f64, real: Option<Cutter>) -> Vec<Warning> {
    let ((solid, outline), part, t, at) = (bar(), part(), tool(flute_len), moves.len() - 1);
    let path = Toolpath::new(moves);
    let cx = VerifyContext {
        stock: Some(&outline), region: &outline, model: Some(&part), tool: &t, cutter: real.or(Some(Cutter::flat(&t))), mode: Mode::Area,
        stock_top_z: 20.0, clearance_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default()
    };
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
    let mut w = verify(&path, &cx);
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    w.retain(|w| matches!(*w, Warning::RapidInStock { at: i } | Warning::ShankHit { at: i, .. } if i == at));
    w
}

/// The issue's rapid along X at the tip's `y` and `z`.
fn hop(y: f64, z: f64, deg: f64) -> Move {
    go(MoveKind::Rapid, (20.0, y, z), (23.0, y, z), lean(deg))
}

fn named(m: Move, flute_len: f64) -> bool {
    let w = last(vec![m], flute_len, None);
    assert!(w.is_empty() || w == [Warning::RapidInStock { at: 0 }], "one word, the cutter's: {w:?}");
    !w.is_empty()
}

/// The table of the issue. The rim is at `y + 3 cos 30`, in the bar past Y -5.
#[test]
fn the_rows_of_the_issue() {
    for y in [-4.5, -5.5, -6.0, -6.5, -7.0] {
        assert!(named(hop(y, 5.0, -30.0), 4.0), "leaning away, tip Y {y}");
    }
    assert!(!named(hop(-8.5, 5.0, -30.0), 4.0), "0.9 mm clear");
    for (y, hit) in [(-6.0, true), (-7.0, true), (-8.5, false)] {
        assert_eq!(named(hop(y, 5.0, 0.0), 4.0), hit, "upright, tip Y {y}");
    }
}

/// The rim is 1.5 mm under a tip that rides over the bar.
#[test]
fn a_tip_over_the_top_with_its_rim_under_it_is_named() {
    for (z, hit) in [(20.5, true), (21.0, true), (21.45, true), (21.6, false)] {
        assert_eq!(named(hop(0.0, z, -30.0), 4.0), hit, "tip Z {z}");
    }
}

/// The tip and its upright disc are beside the bar, and the flutes lean into it.
#[test]
fn flutes_that_lean_into_the_bar_are_named() {
    // Behind the short flutes the neck is in the bar too: that word is #9056's.
    let neck = last(vec![hop(-8.5, 5.0, 30.0)], 4.0, None);
    assert_eq!(neck, vec![Warning::ShankHit { at: 0, part: false, point: None, short_mm: 0.0 }]);
    assert!(named(hop(-8.5, 5.0, 30.0), 20.0));
    assert!(named(hop(-12.0, 5.0, 30.0), 20.0));
    assert!(!named(hop(-8.5, 5.0, -30.0), 20.0), "away from it");
}

/// A leaning slot along X with the tip at `z`, then one rapid from its end.
fn after_slot(z: f64, to: P, flute_len: f64) -> Vec<Warning> {
    let feed = go(MoveKind::Feed, (-15.0, 0.0, z), (10.0, 0.0, z), lean(-30.0));
    last(vec![feed, go(MoveKind::Rapid, (10.0, 0.0, z), to, lean(-30.0))], flute_len, None)
}

#[test]
fn a_rapid_in_the_slot_of_a_leaning_feed_is_clean() {
    for z in [16.0, 17.0] {
        let up = 20.0 * 30f64.to_radians().cos();
        assert_eq!(after_slot(z, (10.0, -10.0, z + up), 10.0), vec![], "up the axis, Z {z}");
        assert_eq!(after_slot(z, (-15.0, 0.0, z), 10.0), vec![], "back through the slot, Z {z}");
    }
}

#[test]
fn a_rapid_out_of_the_slot_of_a_leaning_feed_is_named() {
    let hit = vec![Warning::RapidInStock { at: 1 }];
    assert_eq!(after_slot(16.0, (13.0, 0.0, 16.0), 10.0), hit, "on past its end");
    assert_eq!(after_slot(16.0, (10.0, 0.5, 16.0), 10.0), hit, "into its wall");
    assert_eq!(after_slot(16.0, (-15.0, 0.0, 15.8), 10.0), hit, "into its floor");
    let feed = go(MoveKind::Feed, (-15.0, 0.0, 16.0), (10.0, 0.0, 16.0), lean(-30.0));
    let rapid = go(MoveKind::Rapid, (-15.0, 0.0, 16.0), (10.0, 0.0, 16.0), lean(-30.0));
    let first = last(vec![feed, rapid], 10.0, None);
    assert_eq!(first, vec![], "the slot is there");
    let again = go(MoveKind::Feed, (10.0, 0.0, 16.0), (-15.0, 0.0, 16.0), lean(-30.0));
    let ((solid, outline), t) = (bar(), tool(10.0));
    let path = Toolpath::new(vec![rapid, again]);
    let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: &t, cutter: Some(Cutter::flat(&t)), mode: Mode::Area, stock_top_z: 20.0, clearance_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
    let mut w = Vec::new();
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    assert_eq!(w, vec![Warning::RapidInStock { at: 0 }], "a later cut is no alibi");
}

/// The tool lies along Y, `deep` under the top, and lifts straight up at the end
/// of its slot. The wall there is wider over the middle of the tool: by
/// `3 - sqrt(9 - deep^2)` at the top, 0.17 mm for 1.0 and 0.76 mm for 2.0.
#[test]
fn a_lift_out_of_a_cut_may_scrape_its_wall_by_a_fifth_of_a_millimetre() {
    let run = |deep: f64, between: &[(f64, f64)]| {
        let z = 20.0 - deep;
        let along = |kind, x0: f64, x1: f64| go(kind, (x0, -4.0, z), (x1, -4.0, z), lean(90.0));
        let mut moves = vec![along(MoveKind::Feed, -15.0, 10.0)];
        moves.extend(between.iter().map(|&(x0, x1)| along(MoveKind::Rapid, x0, x1)));
        moves.push(go(MoveKind::Rapid, (10.0, -4.0, z), (10.0, -4.0, 40.0), lean(90.0)));
        let at = moves.len() - 1;
        let w = last(moves, 10.0, None);
        assert!(w.is_empty() || w == [Warning::RapidInStock { at }], "{w:?}");
        !w.is_empty()
    };
    assert!(!run(1.0, &[]), "0.17 mm");
    assert!(run(2.0, &[]), "0.76 mm");
    assert!(run(1.0, &[(10.0, -15.0), (-15.0, 10.0)]), "0.17 mm, and no cut ends there");
}

/// The scrape is for the wall of the cut that ended there. This one ran in air,
/// so a rapid after it that ends `deep` in the raw side of the bar is named.
#[test]
fn a_wall_that_no_cut_touched_gets_no_scrape() {
    let run = |kind: MoveKind, deep: f64| {
        let end = -5.0 - 3.0 * 30f64.to_radians().cos() + deep;
        let air = go(kind, (0.0, -14.0, 5.0), (20.0, -14.0, 5.0), lean(-30.0));
        !last(vec![air, go(MoveKind::Rapid, (20.0, -14.0, 5.0), (20.0, end, 5.0), lean(-30.0))], 4.0, None).is_empty()
    };
    for deep in [0.02, 0.05, 0.10] {
        assert_eq!(run(MoveKind::Feed, deep), run(MoveKind::Rapid, deep), "{deep} mm: a feed in air changes nothing");
    }
    for kind in [MoveKind::Feed, MoveKind::Rapid] {
        assert!(!run(kind, -0.05), "beside the bar");
        // Under half a cell (0.19 mm here) a strip can pass between the points.
        for deep in [0.19, 0.25, 0.30, 0.35, 0.50] {
            assert!(run(kind, deep), "{kind:?}: {deep} mm in raw stock");
        }
    }
}

/// The findings of this law alone on `moves`, with no part.
fn alone(moves: Vec<Move>, flute_len: f64, model_excess: f64) -> Vec<Warning> {
    alone_with(moves, &tool(flute_len), None, model_excess)
}

/// [`alone`] with the tool `t` and the real tip of its cutter.
fn alone_with(moves: Vec<Move>, t: &ToolGeom, real: Option<Cutter>, model_excess: f64) -> Vec<Warning> {
    let ((solid, outline), path) = (bar(), Toolpath::new(moves));
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
    let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: t, cutter: real.or(Some(Cutter::flat(t))), mode: Mode::Area, stock_top_z: 20.0, clearance_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, model_excess, ..Default::default() };
    let mut w = Vec::new();
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
    w
}

/// The tips: flat (`None`), ball, bull nose and point.
fn tips() -> [Option<Cutter>; 4] {
    [None, Some(cutter(3.0, 0.0, 10.0)), Some(cutter(1.0, 0.0, 10.0)), Some(cutter(0.0, 90.0, 10.0))]
}

/// A leaning slot along X, then these rapids.
fn in_slot(rapids: &[(P, P)], real: Option<Cutter>, model_excess: f64) -> Vec<Warning> {
    let mut moves = vec![go(MoveKind::Feed, (-15.0, 0.0, 16.0), (10.0, 0.0, 16.0), lean(-30.0))];
    moves.extend(rapids.iter().map(|&(from, to)| go(MoveKind::Rapid, from, to, lean(-30.0))));
    alone_with(moves, &tool(10.0), real, model_excess)
}

/// The rapid and the cut are read with the same excess, so it refuses no rapid
/// back through the slot, and still one into its wall.
#[test]
fn the_model_excess_is_on_the_cut_too() {
    let (start, end) = ((-15.0, 0.0, 16.0), (10.0, 0.0, 16.0));
    for model_excess in [0.0, 0.0115, 0.0125, 0.015, 0.05, 0.1, 0.2] {
        for real in tips() {
            // No cut ends where the second one starts, so it may not scrape.
            assert_eq!(in_slot(&[(end, start), (start, end)], real, model_excess), vec![], "back and forth in the slot, excess {model_excess}, {real:?}");
            assert_eq!(in_slot(&[(end, (10.0, 0.5, 16.0))], real, model_excess), vec![Warning::RapidInStock { at: 1 }], "into its wall, excess {model_excess}, {real:?}");
        }
    }
}

/// Two slots 5.9 mm apart for a cutter 6 mm wide leave no wall, and 6.1 mm apart
/// one of 0.1 mm. The excess on the cuts does not hide that wall from a rapid
/// across the two.
#[test]
fn the_model_excess_hides_no_wall_that_the_tool_meets() {
    let (s, c) = 30f64.to_radians().sin_cos();
    let across = |apart: f64, model_excess: f64| {
        // Square to the axis, so the two floors are one plane.
        let (y, z) = (-0.5 * apart * c, 16.0 - 0.5 * apart * s);
        let (y2, z2) = (y + apart * c, z + apart * s);
        let slot = |y: f64, z: f64| go(MoveKind::Feed, (-15.0, y, z), (40.0, y, z), lean(-30.0));
        let mut w = Vec::new();
        // The lattice starts at the rapid, so its start moves the points over the wall.
        for d in (0..10).map(|k| 0.05 * f64::from(k)) {
            let start = (5.0, y + d * c, z + d * s);
            let back = go(MoveKind::Rapid, (40.0, y2, z2), start, lean(-30.0));
            let over = go(MoveKind::Rapid, start, (5.0, y2, z2), lean(-30.0));
            w.extend(alone_with(vec![slot(y, z), slot(y2, z2), back, over], &tool(20.0), None, model_excess));
        }
        w.retain(|w| matches!(w, Warning::RapidInStock { at: 3 }));
        !w.is_empty()
    };
    for model_excess in [0.0, 0.1, 0.2] {
        assert!(!across(5.9, model_excess), "no wall, excess {model_excess}");
        assert!(across(6.1, model_excess), "a wall of 0.1 mm, excess {model_excess}");
    }
}

/// The corner of a bull nose and the cone of a point cut too. A rapid that goes
/// back and 0.8 mm up the axis is in the slot. One into its floor or its wall is
/// not. The first rapid leaves the cut, so the second one gets no scrape.
#[test]
fn a_tip_that_is_no_ball_goes_back_through_its_own_slot() {
    let (start, end) = ((-15.0, 0.0, 16.0), (10.0, 0.0, 16.0));
    let (s, c) = 30f64.to_radians().sin_cos();
    for real in tips() {
        let second = |to: P| in_slot(&[(end, start), (start, to)], real, 0.0);
        assert_eq!(second((5.0, -0.8 * s, 16.0 + 0.8 * c)), vec![], "along the slot and up the axis, {real:?}");
        let hit = vec![Warning::RapidInStock { at: 2 }];
        assert_eq!(second((5.0, 0.5 * s, 16.0 - 0.5 * c)), hit, "down the axis into the floor, {real:?}");
        assert_eq!(second((5.0, 0.5 * c, 16.0 + 0.5 * s)), hit, "across the axis into the wall, {real:?}");
    }
}

/// The turn law of #9766 for the flutes alone: 8 mm of them and nothing behind.
/// From B 100 to B -100 a machine can go through the upright or under the tip.
/// The flutes are 4.3 mm under the tip at both ends and 8 mm on the way under it.
#[test]
fn a_turn_of_the_flutes_that_can_go_two_ways_round_is_named() {
    let t = ToolGeom { shank_len: 0.0, holder_len: 0.0, ..tool(8.0) };
    let b = |deg: f64| Some([deg.to_radians().sin(), 0.0, deg.to_radians().cos()]);
    let swing = |z: f64, from: f64| {
        let at = (10.0, 0.0, z);
        alone_with(vec![go(MoveKind::Rapid, at, at, b(from)), go(MoveKind::Rapid, at, at, b(-from))], &t, None, 0.0)
    };
    for from in [100.0, -100.0] {
        assert_eq!(swing(24.6, from), vec![Warning::RapidInStock { at: 1 }], "clear at both ends, from B {from}");
        assert_eq!(swing(40.0, from), vec![], "clear each way, from B {from}");
    }
    for from in [80.0, -80.0] {
        assert_eq!(swing(23.1, from), vec![], "one short way, over the top, from B {from}");
    }
}

/// [`Flutes::sweep_holds`] against [`Flutes::span`] at places along the way.
#[test]
fn a_sweep_holds_the_points_of_each_place_and_no_others() {
    let (p0, p1) = (Point3::new(-4.0, 1.0, 2.0), Point3::new(5.0, -1.0, 3.0));
    for (real, deg) in tips().into_iter().flatten().flat_map(|c| [10.0, 45.0, 90.0].map(|d| (c, d))) {
        let f = Flutes::of(&real, 0.0).expect("flutes");
        let a = lean(deg).expect("axis");
        for (i, j, k) in (-9..=9).flat_map(|i| (-9..=9).flat_map(move |j| (-9..=9).map(move |k| (i, j, k)))) {
            let p = Point3::new(f64::from(i), 1.3 * f64::from(j), 1.3 * f64::from(k));
            // How far the point is inside the span of the nearest place.
            let deep = (0..=400).map(|n| f64::from(n) / 400.0).filter_map(|t| {
                let tip = Point3::new(p0.x + 9.0 * t, p0.y - 2.0 * t, p0.z + t);
                f.span(&a, p.x - tip.x, p.y - tip.y).map(|(lo, hi)| (p.z - tip.z - lo).min(tip.z + hi - p.z))
            });
            let deep = deep.fold(f64::NEG_INFINITY, f64::max);
            let held = f.sweep_holds((p0, p1), &a, p, 0.0);
            assert!(!(deep > 1e-6 && !held), "{real:?} at {deg}: {p:?} is {deep} mm inside");
            // Places 0.023 mm apart: a point that is out by more than a step is out.
            assert!(!(held && deep < -0.3), "{real:?} at {deg}: {p:?} is {deep} mm outside");
        }
    }
}

/// A cut that leans into the side of the bar, then one in the air over it. The
/// rapid out of the second one goes down the axis to the place of the first, and
/// gets no scrape there.
#[test]
fn the_wall_of_an_earlier_cut_gets_no_scrape() {
    let run = |deep: f64| {
        let (y, up) = (-8.5 + deep, 5.0 + 40.0 * 30f64.to_radians().cos());
        let mut w = alone(vec![
            go(MoveKind::Feed, (0.0, -8.5, 5.0), (20.0, -8.5, 5.0), lean(30.0)),
            go(MoveKind::Rapid, (20.0, -8.5, 5.0), (0.0, y + 20.0, up), lean(30.0)),
            go(MoveKind::Feed, (0.0, y + 20.0, up), (20.0, y + 20.0, up), lean(30.0)),
            go(MoveKind::Rapid, (20.0, y + 20.0, up), (20.0, y, 5.0), lean(30.0)),
        ], 20.0, 0.0);
        w.retain(|w| !matches!(w, Warning::RapidInStock { at: 1 }));
        w
    };
    assert_eq!(run(0.0), vec![], "the first cut made this room");
    assert_eq!(run(0.1), vec![Warning::RapidInStock { at: 3 }], "0.1 mm past its wall");
}

/// Run time, by hand: `--ignored --nocapture`. No rapid is named, the slow case.
#[test]
#[ignore = "a measurement"]
fn time_of_many_lifts() {
    let p = Point2::new;
    let outline = Region::new(vec![Loop::new(vec![p(0.0, 0.0), p(100.0, 0.0), p(100.0, 100.0), p(0.0, 100.0)]).expect("loop")]).expect("region");
    let solid = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(100.0, 100.0, 20.0));
    let t = tool(20.0);
    for (real, passes) in [(None, 40), (None, 120), (Some(cutter(3.0, 0.0, 20.0)), 40), (Some(cutter(3.0, 0.0, 20.0)), 160), (Some(cutter(1.0, 0.0, 20.0)), 40), (Some(cutter(1.0, 0.0, 20.0)), 160)] {
        let mut moves = Vec::new();
        for k in 0..passes {
            let y = 10.0 + 0.5 * f64::from(k);
            moves.push(go(MoveKind::Feed, (10.0, y, 17.0), (90.0, y, 17.0), lean(-30.0)));
            moves.push(go(MoveKind::Rapid, (90.0, y, 17.0), (90.0, y, 40.0), lean(-30.0)));
            moves.push(go(MoveKind::Rapid, (90.0, y, 40.0), (10.0, y + 0.5, 40.0), lean(-30.0)));
        }
        let path = Toolpath::new(moves);
        let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: &t, cutter: real.or(Some(Cutter::flat(&t))), mode: Mode::Area, stock_top_z: 20.0, clearance_z: 30.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
        let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
        let mut w = Vec::new();
        let start = std::time::Instant::now();
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
        println!("corner {:?} passes {passes}: {:?}, {} named", real.map(|c| c.corner_r), start.elapsed(), w.len());
    }
}

/// At 45 degrees a flat end is 2.12 mm under its tip and a ball 0.88 mm.
#[test]
fn the_real_tip_is_read() {
    let ride = |z: f64, real: Option<Cutter>| !last(vec![hop(0.0, z, 45.0)], 8.0, real).is_empty();
    let ball = Some(cutter(3.0, 0.0, 8.0));
    assert!(ride(21.0, None) && ride(22.0, None) && !ride(22.2, None), "flat");
    assert!(ride(20.7, ball) && !ride(21.0, ball), "ball");
}

/// `span` against points of the solid: no point of a body is outside it, and
/// its ends are on the border.
#[test]
fn a_span_is_the_line_through_the_body() {
    let bodies = [cutter(0.0, 0.0, 12.0), cutter(3.0, 0.0, 12.0), cutter(1.0, 0.0, 12.0), cutter(0.0, 90.0, 12.0)];
    for (c, deg) in bodies.iter().flat_map(|c| [0.0, 1.0, 30.0, 45.0, 89.0, 120.0].map(|d| (c, d))) {
        let f = Flutes::of(c, 0.0).expect("flutes");
        let a = lean(deg).expect("axis");
        let inside = |dx: f64, dy: f64, u: f64, more: f64| {
            let s = dy * a[1] + u * a[2];
            let out = (dx * dx + dy * dy + u * u - s * s).max(0.0).sqrt();
            s >= -more && s <= f.len + more && out <= f.rho(s.clamp(0.0, f.len)) + more
        };
        for (i, j) in (-8..=8).flat_map(|i| (-28..=28).map(move |j| (i, j))) {
            let (dx, dy) = (f64::from(i) * 0.47, f64::from(j) * 0.53);
            let span = f.span(&a, dx, dy);
            let held: Vec<f64> = (-300..=300).map(|k| f64::from(k) * 0.05).filter(|u| inside(dx, dy, *u, 0.0)).collect();
            if let (Some(lo), Some(hi)) = (held.first(), held.last()) {
                let (a, b) = span.unwrap_or_else(|| panic!("{deg}: a miss at {dx}, {dy}"));
                assert!(a <= lo + 1e-6 && b >= hi - 1e-6 && a > lo - 0.0501 && b < hi + 0.0501, "{deg}: {a}..{b} for {lo}..{hi}");
            } else if let Some((a, b)) = span {
                assert!(b - a <= 0.0501 && inside(dx, dy, 0.5 * (a + b), 1e-6), "{deg}: {a}..{b} where no point is");
            }
        }
    }
}

#[test]
fn what_can_not_be_read_is_named() {
    let (solid, outline) = bar();
    let stock = StandingStock { solid: Some(&solid.facets), outline: Some(&outline), facets: Some(&solid.facets), prior: None };
    let path = Toolpath::new(vec![hop(0.0, 60.0, 30.0)]);
    for t in [ToolGeom { radius: f64::NAN, ..tool(4.0) }, ToolGeom { flute_len: f64::NAN, ..tool(4.0) }] {
        let cx = VerifyContext { stock: Some(&outline), region: &outline, tool: &t, mode: Mode::Area, stock_top_z: 20.0, gouge_tol: 0.01, z_tol: 1e-3, ..Default::default() };
        let mut w = Vec::new();
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &stock, &mut w);
        assert!(w.len() == 1 && w.iter().all(Warning::blocks_post), "{t:?}: {w:?}");
    }
}
